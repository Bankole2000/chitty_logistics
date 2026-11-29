//! Vehicle classes and fare rules (TASK-008; FT-065; FR-028). Money is integer kobo (`i64`).
//!
//! - `GET`/`POST /vehicle-classes`, `PATCH /vehicle-classes/{id}`: the classes Chitty offers
//!   (none are seeded). Classes are renamed or deactivated, never deleted; the key never
//!   changes.
//! - `GET`/`POST /fare-rules`, `PATCH /fare-rules/{id}`, `GET /fare-rules/{id}/history`: the
//!   price of rides of a vehicle class within a served city.
//! - `GET`/`POST /route-prices`, `PATCH /route-prices/{id}`, `GET /route-prices/{id}/history`:
//!   the price of a ride of a vehicle class on an inter-state route.
//!
//! Prices are versioned: a change ends the current version (`valid_to`) and inserts a new one
//! starting at the same instant, and old versions are kept, so a booking keeps the price of
//! the version it records. Reading needs `fare_rule.edit` or `report.view`; changing needs
//! `fare_rule.edit` and a reason, recorded with the change in its audit entry.
//!
//! Bookings (M2) ask [`rule_at`] and [`route_price_at`] for the version in force at a time
//! (the M1 J-10 wave contract).

use axum::{
    Json, Router,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::{HeaderMap, StatusCode},
    routing::{get, patch},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgExecutor, Postgres, Transaction};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    audit,
    auth::{Permission, StaffIdentity},
    error::{ApiError, ErrorBody},
    service_areas::{entry, path, query, vanished},
    staff::{body, conflict, invalid, required_reason},
    state::AppState,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/vehicle-classes",
            get(list_vehicle_classes).post(create_vehicle_class),
        )
        .route("/vehicle-classes/{id}", patch(edit_vehicle_class))
        .route("/fare-rules", get(list_fare_rules).post(create_fare_rule))
        .route("/fare-rules/{id}", patch(edit_fare_rule))
        .route("/fare-rules/{id}/history", get(fare_rule_history))
        .route(
            "/route-prices",
            get(list_route_prices).post(create_route_price),
        )
        .route("/route-prices/{id}", patch(edit_route_price))
        .route("/route-prices/{id}/history", get(route_price_history))
}

/// Who may read classes and prices: those who change them, and those who report on them.
const READ: &[Permission] = &[Permission::FareRuleEdit, Permission::ReportView];

const CLASS_KEY_MAX_LENGTH: usize = 50;
const CLASS_NAME_MAX_LENGTH: usize = 100;
const SEATS_MAX: i32 = 100;

// SQL fragments; literals, so queries are built with `concat!`.

macro_rules! class_select {
    () => {
        "SELECT id, key, name, seats_min, active, created_at, updated_at FROM vehicle_classes"
    };
}

macro_rules! rule_select {
    () => {
        "SELECT r.id, v.id AS version_id, r.vehicle_class_id, r.city_id, v.base_fare, v.per_km,
            v.per_minute, v.minimum_fare, v.cancellation_fee, v.valid_from, v.valid_to,
            v.created_by
         FROM fare_rules r JOIN fare_rule_versions v ON v.rule_id = r.id"
    };
}

macro_rules! route_price_select {
    () => {
        "SELECT p.id, v.id AS version_id, p.vehicle_class_id, p.route_id, v.price, v.valid_from,
            v.valid_to, v.created_by
         FROM route_prices p JOIN route_price_versions v ON v.route_price_id = p.id"
    };
}

// --- Wave contract ---

/// A version of the price of rides of one vehicle class within one city, in kobo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema, sqlx::FromRow)]
pub struct FareRule {
    /// The rule's id; the same for every version.
    pub id: Uuid,
    /// This version's id: what a booking records to keep its price.
    pub version_id: Uuid,
    pub vehicle_class_id: Uuid,
    pub city_id: Uuid,
    #[schema(example = 50000)]
    pub base_fare: i64,
    #[schema(example = 15000)]
    pub per_km: i64,
    #[schema(example = 2000)]
    pub per_minute: i64,
    #[schema(example = 150000)]
    pub minimum_fare: i64,
    #[schema(example = 50000)]
    pub cancellation_fee: i64,
    /// When this version came into force.
    pub valid_from: DateTime<Utc>,
    /// When it was replaced; null while in force.
    pub valid_to: Option<DateTime<Utc>>,
    /// The staff member who set it.
    pub created_by: Option<Uuid>,
}

/// A version of the price of a ride of one vehicle class on one inter-state route, in kobo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema, sqlx::FromRow)]
pub struct RoutePrice {
    /// The route price's id; the same for every version.
    pub id: Uuid,
    /// This version's id: what a booking records to keep its price.
    pub version_id: Uuid,
    pub vehicle_class_id: Uuid,
    pub route_id: Uuid,
    #[schema(example = 2500000)]
    pub price: i64,
    pub valid_from: DateTime<Utc>,
    pub valid_to: Option<DateTime<Utc>>,
    pub created_by: Option<Uuid>,
}

/// The fare rule version in force for `class` (a vehicle class id) in `city` (a service city
/// id) at `at`, if any. It does not check that the class is active or the city served now:
/// callers pricing a new booking check those themselves.
pub async fn rule_at<'e>(
    db: impl PgExecutor<'e>,
    class: Uuid,
    city: Uuid,
    at: DateTime<Utc>,
) -> Result<Option<FareRule>, sqlx::Error> {
    sqlx::query_as(concat!(
        rule_select!(),
        " WHERE r.vehicle_class_id = $1 AND r.city_id = $2
            AND v.valid_from <= $3 AND (v.valid_to IS NULL OR v.valid_to > $3)
          ORDER BY v.valid_from DESC LIMIT 1"
    ))
    .bind(class)
    .bind(city)
    .bind(at)
    .fetch_optional(db)
    .await
}

/// The route price version in force for `class` on `route` (a service route id) at `at`, if
/// any. Like [`rule_at`], it does not check that the class is active or the route offered.
pub async fn route_price_at<'e>(
    db: impl PgExecutor<'e>,
    class: Uuid,
    route: Uuid,
    at: DateTime<Utc>,
) -> Result<Option<RoutePrice>, sqlx::Error> {
    sqlx::query_as(concat!(
        route_price_select!(),
        " WHERE p.vehicle_class_id = $1 AND p.route_id = $2
            AND v.valid_from <= $3 AND (v.valid_to IS NULL OR v.valid_to > $3)
          ORDER BY v.valid_from DESC LIMIT 1"
    ))
    .bind(class)
    .bind(route)
    .bind(at)
    .fetch_optional(db)
    .await
}

// --- Requests and responses ---

/// A class of vehicle Chitty offers rides in.
#[derive(Debug, Clone, Serialize, ToSchema, sqlx::FromRow)]
pub struct VehicleClass {
    pub id: Uuid,
    /// A stable identifier: lowercase letters, digits and `_`, starting with a letter.
    #[schema(example = "sedan")]
    pub key: String,
    #[schema(example = "Sedan")]
    pub name: String,
    /// The fewest passenger seats a vehicle of the class has.
    #[schema(example = 4)]
    pub seats_min: i32,
    /// False once deactivated: no new prices can be set for it.
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VehicleClassList {
    /// Every class, deactivated ones included, by name.
    pub vehicle_classes: Vec<VehicleClass>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateVehicleClassRequest {
    /// At most 50 lowercase letters, digits and `_`, starting with a letter; unique.
    #[schema(example = "sedan")]
    pub key: String,
    #[schema(example = "Sedan")]
    pub name: String,
    #[schema(example = 4)]
    pub seats_min: i32,
    /// Why, recorded in the audit entry. Required, at most 1000 characters.
    #[schema(example = "Launching sedans")]
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EditVehicleClassRequest {
    /// A new name; unchanged when omitted.
    pub name: Option<String>,
    /// A new seat minimum; unchanged when omitted.
    pub seats_min: Option<i32>,
    /// `false` deactivates the class, `true` reactivates it; unchanged when omitted.
    pub active: Option<bool>,
    /// Why, recorded in the audit entry. Required, at most 1000 characters.
    pub reason: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FareRuleQuery {
    /// Only the rules of this vehicle class.
    pub vehicle_class_id: Option<Uuid>,
    /// Only the rules of this city.
    pub city_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FareRuleList {
    /// The versions in force now, one per rule.
    pub fare_rules: Vec<FareRule>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateFareRuleRequest {
    /// An active vehicle class.
    pub vehicle_class_id: Uuid,
    /// A city served now (active, in a served state).
    pub city_id: Uuid,
    /// Kobo, at least 0.
    #[schema(example = 50000)]
    pub base_fare: i64,
    #[schema(example = 15000)]
    pub per_km: i64,
    #[schema(example = 2000)]
    pub per_minute: i64,
    #[schema(example = 150000)]
    pub minimum_fare: i64,
    #[schema(example = 50000)]
    pub cancellation_fee: i64,
    /// Why, recorded in the audit entry. Required, at most 1000 characters.
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EditFareRuleRequest {
    /// Kobo, at least 0; each amount is unchanged when omitted.
    pub base_fare: Option<i64>,
    pub per_km: Option<i64>,
    pub per_minute: Option<i64>,
    pub minimum_fare: Option<i64>,
    pub cancellation_fee: Option<i64>,
    /// Why, recorded in the audit entry. Required, at most 1000 characters.
    pub reason: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FareRuleHistory {
    /// Every version of the rule, newest first; the first is in force (`valid_to` null).
    pub versions: Vec<FareRule>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RoutePriceQuery {
    /// Only the prices of this vehicle class.
    pub vehicle_class_id: Option<Uuid>,
    /// Only the prices of this route.
    pub route_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RoutePriceList {
    /// The versions in force now, one per route price.
    pub route_prices: Vec<RoutePrice>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateRoutePriceRequest {
    /// An active vehicle class.
    pub vehicle_class_id: Uuid,
    /// A route offered now (active, with both states served).
    pub route_id: Uuid,
    /// Kobo, at least 0.
    #[schema(example = 2500000)]
    pub price: i64,
    /// Why, recorded in the audit entry. Required, at most 1000 characters.
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EditRoutePriceRequest {
    /// Kobo, at least 0.
    #[schema(example = 2700000)]
    pub price: i64,
    /// Why, recorded in the audit entry. Required, at most 1000 characters.
    pub reason: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RoutePriceHistory {
    /// Every version of the route price, newest first; the first is in force.
    pub versions: Vec<RoutePrice>,
}

// --- Helpers ---

fn class_key(key: &str) -> Result<String, ApiError> {
    let key = key.trim();
    let valid = !key.is_empty()
        && key.len() <= CLASS_KEY_MAX_LENGTH
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !valid {
        return Err(invalid(
            "key",
            "format",
            "The key must have at most 50 lowercase letters, digits and underscores, starting with a letter.",
        ));
    }
    Ok(key.to_string())
}

fn class_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > CLASS_NAME_MAX_LENGTH {
        return Err(invalid(
            "name",
            "length",
            "The name must have between 1 and 100 characters.",
        ));
    }
    Ok(name.to_string())
}

fn seats(seats_min: i32) -> Result<i32, ApiError> {
    if !(1..=SEATS_MAX).contains(&seats_min) {
        return Err(invalid(
            "seats_min",
            "range",
            "The seat minimum must be between 1 and 100.",
        ));
    }
    Ok(seats_min)
}

/// 422 unless the amount is at least 0 kobo.
fn amount(field: &'static str, value: i64) -> Result<i64, ApiError> {
    if value < 0 {
        return Err(invalid(
            field,
            "negative",
            "Amounts are in kobo and cannot be negative.",
        ));
    }
    Ok(value)
}

fn class_json(c: &VehicleClass) -> Value {
    json!({"key": c.key, "name": c.name, "seats_min": c.seats_min, "active": c.active})
}

fn rule_json(r: &FareRule) -> Value {
    json!({
        "version_id": r.version_id,
        "vehicle_class_id": r.vehicle_class_id,
        "city_id": r.city_id,
        "base_fare": r.base_fare,
        "per_km": r.per_km,
        "per_minute": r.per_minute,
        "minimum_fare": r.minimum_fare,
        "cancellation_fee": r.cancellation_fee,
    })
}

fn route_price_json(p: &RoutePrice) -> Value {
    json!({
        "version_id": p.version_id,
        "vehicle_class_id": p.vehicle_class_id,
        "route_id": p.route_id,
        "price": p.price,
    })
}

/// The moment a new version starts and the current one ends. `clock_timestamp()`, taken
/// after the rule's row lock, rather than the transaction's start time, so versions written
/// one after another never overlap.
async fn version_time(tx: &mut Transaction<'_, Postgres>) -> Result<DateTime<Utc>, sqlx::Error> {
    sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&mut **tx)
        .await
}

/// 422 unless the vehicle class exists and is active.
async fn check_class_active(tx: &mut Transaction<'_, Postgres>, id: Uuid) -> Result<(), ApiError> {
    let active: Option<bool> =
        sqlx::query_scalar("SELECT active FROM vehicle_classes WHERE id = $1 FOR SHARE")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?;
    match active {
        None => Err(invalid(
            "vehicle_class_id",
            "unknown",
            "No vehicle class has this id.",
        )),
        Some(false) => Err(invalid(
            "vehicle_class_id",
            "inactive",
            "This vehicle class is deactivated. Reactivate it first.",
        )),
        Some(true) => Ok(()),
    }
}

async fn load_class<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
) -> Result<Option<VehicleClass>, sqlx::Error> {
    sqlx::query_as(concat!(class_select!(), " WHERE id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await
}

async fn current_rule<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
) -> Result<Option<FareRule>, sqlx::Error> {
    sqlx::query_as(concat!(
        rule_select!(),
        " WHERE r.id = $1 AND v.valid_to IS NULL"
    ))
    .bind(id)
    .fetch_optional(db)
    .await
}

async fn current_route_price<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
) -> Result<Option<RoutePrice>, sqlx::Error> {
    sqlx::query_as(concat!(
        route_price_select!(),
        " WHERE p.id = $1 AND v.valid_to IS NULL"
    ))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// The amounts of a fare rule version, in the order of the version table's columns.
type Amounts = [i64; 5];

async fn insert_rule_version(
    tx: &mut Transaction<'_, Postgres>,
    rule_id: Uuid,
    a: Amounts,
    at: DateTime<Utc>,
    staff_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO fare_rule_versions (rule_id, base_fare, per_km, per_minute, minimum_fare,
             cancellation_fee, valid_from, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(rule_id)
    .bind(a[0])
    .bind(a[1])
    .bind(a[2])
    .bind(a[3])
    .bind(a[4])
    .bind(at)
    .bind(staff_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn insert_route_price_version(
    tx: &mut Transaction<'_, Postgres>,
    route_price_id: Uuid,
    price: i64,
    at: DateTime<Utc>,
    staff_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO route_price_versions (route_price_id, price, valid_from, created_by)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(route_price_id)
    .bind(price)
    .bind(at)
    .bind(staff_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

// --- Vehicle class handlers ---

/// `GET /vehicle-classes`
#[utoipa::path(
    get,
    path = "/vehicle-classes",
    tag = "fares",
    operation_id = "vehicle_classes_list",
    summary = "List vehicle classes",
    description = "Every class, deactivated ones included. Needs `fare_rule.edit` or `report.view`.",
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The classes.", body = VehicleClassList),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `fare_rule.edit` and `report.view`.", body = ErrorBody),
    )
)]
pub async fn list_vehicle_classes(
    State(state): State<AppState>,
    staff: StaffIdentity,
) -> Result<Json<VehicleClassList>, ApiError> {
    staff.require_any(READ)?;
    let vehicle_classes: Vec<VehicleClass> =
        sqlx::query_as(concat!(class_select!(), " ORDER BY lower(name), key"))
            .fetch_all(&state.db)
            .await?;
    Ok(Json(VehicleClassList { vehicle_classes }))
}

/// `POST /vehicle-classes`
#[utoipa::path(
    post,
    path = "/vehicle-classes",
    tag = "fares",
    operation_id = "vehicle_class_create",
    summary = "Add a vehicle class",
    description = "The key is a stable identifier clients use and never changes; 409 `vehicle_class_key_taken` if another class has it. Needs `fare_rule.edit`.",
    request_body = CreateVehicleClassRequest,
    security(("staff_session" = [])),
    responses(
        (status = 201, description = "Created.", body = VehicleClass),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `fare_rule.edit`.", body = ErrorBody),
        (status = 409, description = "`vehicle_class_key_taken`.", body = ErrorBody),
        (status = 422, description = "`invalid_request`: bad key, name, seat minimum or reason (`details.fields`).", body = ErrorBody),
    )
)]
pub async fn create_vehicle_class(
    State(state): State<AppState>,
    staff: StaffIdentity,
    headers: HeaderMap,
    req: Result<Json<CreateVehicleClassRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<VehicleClass>), ApiError> {
    staff.require(Permission::FareRuleEdit)?;
    let req = body(req)?;
    let key = class_key(&req.key)?;
    let name = class_name(&req.name)?;
    let seats_min = seats(req.seats_min)?;
    let reason = required_reason(&req.reason)?;

    let mut tx = state.db.begin().await?;
    let class: Option<VehicleClass> = sqlx::query_as(
        "INSERT INTO vehicle_classes (key, name, seats_min) VALUES ($1, $2, $3)
         ON CONFLICT (key) DO NOTHING
         RETURNING id, key, name, seats_min, active, created_at, updated_at",
    )
    .bind(&key)
    .bind(&name)
    .bind(seats_min)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(class) = class else {
        return Err(conflict(
            "vehicle_class_key_taken",
            "Another vehicle class already has this key.",
        ));
    };
    audit::record(
        &mut tx,
        &entry(
            &staff,
            "fare_rule.vehicle_class_create",
            "vehicle_class",
            class.id.to_string(),
            None,
            class_json(&class),
            reason,
            &headers,
        ),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(class)))
}

/// `PATCH /vehicle-classes/{id}`
#[utoipa::path(
    patch,
    path = "/vehicle-classes/{id}",
    tag = "fares",
    operation_id = "vehicle_class_edit",
    summary = "Rename a vehicle class, change its seat minimum, or deactivate it",
    description = "Changes only the fields given; the key never changes. A deactivated class keeps its prices, but no new ones can be set for it. Changing nothing writes no audit entry. Needs `fare_rule.edit`.",
    params(("id" = Uuid, Path, description = "The class's id.")),
    request_body = EditVehicleClassRequest,
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The class.", body = VehicleClass),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `fare_rule.edit`.", body = ErrorBody),
        (status = 404, description = "`not_found`: no such class.", body = ErrorBody),
        (status = 422, description = "`invalid_request`: bad name, seat minimum or reason.", body = ErrorBody),
    )
)]
pub async fn edit_vehicle_class(
    State(state): State<AppState>,
    staff: StaffIdentity,
    headers: HeaderMap,
    id: Result<Path<Uuid>, PathRejection>,
    req: Result<Json<EditVehicleClassRequest>, JsonRejection>,
) -> Result<Json<VehicleClass>, ApiError> {
    staff.require(Permission::FareRuleEdit)?;
    let id = path(id)?;
    let req = body(req)?;
    let name = req.name.as_deref().map(class_name).transpose()?;
    let seats_min = req.seats_min.map(seats).transpose()?;
    let reason = required_reason(&req.reason)?;

    let mut tx = state.db.begin().await?;
    let before: VehicleClass =
        sqlx::query_as(concat!(class_select!(), " WHERE id = $1 FOR UPDATE"))
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(ApiError::not_found)?;
    let name = name.unwrap_or_else(|| before.name.clone());
    let seats_min = seats_min.unwrap_or(before.seats_min);
    let active = req.active.unwrap_or(before.active);
    if name == before.name && seats_min == before.seats_min && active == before.active {
        tx.commit().await?;
        return Ok(Json(before));
    }
    sqlx::query("UPDATE vehicle_classes SET name = $2, seats_min = $3, active = $4 WHERE id = $1")
        .bind(id)
        .bind(&name)
        .bind(seats_min)
        .bind(active)
        .execute(&mut *tx)
        .await?;
    let class = load_class(&mut *tx, id)
        .await?
        .ok_or_else(|| vanished("vehicle class"))?;
    audit::record(
        &mut tx,
        &entry(
            &staff,
            "fare_rule.vehicle_class_edit",
            "vehicle_class",
            id.to_string(),
            Some(class_json(&before)),
            class_json(&class),
            reason,
            &headers,
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(class))
}

// --- Fare rule handlers ---

/// `GET /fare-rules`
#[utoipa::path(
    get,
    path = "/fare-rules",
    tag = "fares",
    operation_id = "fare_rules_list",
    summary = "List the fare rules in force",
    description = "The version in force of every rule, by class and city; past versions are at `GET /fare-rules/{id}/history`. Needs `fare_rule.edit` or `report.view`.",
    params(FareRuleQuery),
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The rules.", body = FareRuleList),
        (status = 400, description = "`bad_request`: a malformed query parameter.", body = ErrorBody),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `fare_rule.edit` and `report.view`.", body = ErrorBody),
    )
)]
pub async fn list_fare_rules(
    State(state): State<AppState>,
    staff: StaffIdentity,
    q: Result<Query<FareRuleQuery>, QueryRejection>,
) -> Result<Json<FareRuleList>, ApiError> {
    staff.require_any(READ)?;
    let q = query(q)?;
    let fare_rules: Vec<FareRule> = sqlx::query_as(concat!(
        rule_select!(),
        " WHERE v.valid_to IS NULL
            AND ($1::uuid IS NULL OR r.vehicle_class_id = $1)
            AND ($2::uuid IS NULL OR r.city_id = $2)
          ORDER BY r.vehicle_class_id, r.city_id"
    ))
    .bind(q.vehicle_class_id)
    .bind(q.city_id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(FareRuleList { fare_rules }))
}

/// `POST /fare-rules`
#[utoipa::path(
    post,
    path = "/fare-rules",
    tag = "fares",
    operation_id = "fare_rule_create",
    summary = "Price a vehicle class in a served city",
    description = "Creates the rule and its first version, in force at once. The class must be active and the city served now. One rule per class and city: a pair that has one is refused with 409 `fare_rule_exists` (`details.fare_rule_id`); change that rule instead. Needs `fare_rule.edit`.",
    request_body = CreateFareRuleRequest,
    security(("staff_session" = [])),
    responses(
        (status = 201, description = "Created.", body = FareRule),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `fare_rule.edit`.", body = ErrorBody),
        (status = 409, description = "`fare_rule_exists`: the class already has a rule in this city.", body = ErrorBody),
        (status = 422, description = "`invalid_request`: a negative amount, an unknown or inactive class, an unknown or unserved city, or a bad reason (`details.fields`).", body = ErrorBody),
    )
)]
pub async fn create_fare_rule(
    State(state): State<AppState>,
    staff: StaffIdentity,
    headers: HeaderMap,
    req: Result<Json<CreateFareRuleRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<FareRule>), ApiError> {
    staff.require(Permission::FareRuleEdit)?;
    let req = body(req)?;
    let amounts: Amounts = [
        amount("base_fare", req.base_fare)?,
        amount("per_km", req.per_km)?,
        amount("per_minute", req.per_minute)?,
        amount("minimum_fare", req.minimum_fare)?,
        amount("cancellation_fee", req.cancellation_fee)?,
    ];
    let reason = required_reason(&req.reason)?;

    let mut tx = state.db.begin().await?;
    check_class_active(&mut tx, req.vehicle_class_id).await?;
    let served: Option<bool> = sqlx::query_scalar(
        "SELECT c.active AND EXISTS (SELECT 1 FROM service_states s
                                     WHERE s.state_code = c.state_code AND s.served)
         FROM service_cities c WHERE c.id = $1",
    )
    .bind(req.city_id)
    .fetch_optional(&mut *tx)
    .await?;
    match served {
        None => return Err(invalid("city_id", "unknown", "No city has this id.")),
        Some(false) => {
            return Err(invalid(
                "city_id",
                "not_served",
                "This city is not served. Serve it first.",
            ));
        }
        Some(true) => {}
    }
    let id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO fare_rules (vehicle_class_id, city_id) VALUES ($1, $2)
         ON CONFLICT (vehicle_class_id, city_id) DO NOTHING RETURNING id",
    )
    .bind(req.vehicle_class_id)
    .bind(req.city_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(id) = id else {
        let existing: Uuid = sqlx::query_scalar(
            "SELECT id FROM fare_rules WHERE vehicle_class_id = $1 AND city_id = $2",
        )
        .bind(req.vehicle_class_id)
        .bind(req.city_id)
        .fetch_one(&mut *tx)
        .await?;
        return Err(conflict(
            "fare_rule_exists",
            "This vehicle class already has a fare rule in this city. Change it instead.",
        )
        .with_details(json!({"fare_rule_id": existing})));
    };
    let at = version_time(&mut tx).await?;
    insert_rule_version(&mut tx, id, amounts, at, staff.staff_id).await?;
    let rule = current_rule(&mut *tx, id)
        .await?
        .ok_or_else(|| vanished("fare rule"))?;
    audit::record(
        &mut tx,
        &entry(
            &staff,
            "fare_rule.create",
            "fare_rule",
            id.to_string(),
            None,
            rule_json(&rule),
            reason,
            &headers,
        ),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(rule)))
}

/// `PATCH /fare-rules/{id}`
#[utoipa::path(
    patch,
    path = "/fare-rules/{id}",
    tag = "fares",
    operation_id = "fare_rule_edit",
    summary = "Change a fare rule's prices",
    description = "Ends the version in force and starts a new one at the same instant with the amounts given (the others unchanged). Bookings already priced keep the version they recorded. Changing nothing creates no version and writes no audit entry. Needs `fare_rule.edit`.",
    params(("id" = Uuid, Path, description = "The rule's id.")),
    request_body = EditFareRuleRequest,
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The new version (or the current one, if nothing changed).", body = FareRule),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `fare_rule.edit`.", body = ErrorBody),
        (status = 404, description = "`not_found`: no such rule.", body = ErrorBody),
        (status = 422, description = "`invalid_request`: a negative amount or a bad reason.", body = ErrorBody),
    )
)]
pub async fn edit_fare_rule(
    State(state): State<AppState>,
    staff: StaffIdentity,
    headers: HeaderMap,
    id: Result<Path<Uuid>, PathRejection>,
    req: Result<Json<EditFareRuleRequest>, JsonRejection>,
) -> Result<Json<FareRule>, ApiError> {
    staff.require(Permission::FareRuleEdit)?;
    let id = path(id)?;
    let req = body(req)?;
    let changes = [
        req.base_fare.map(|v| amount("base_fare", v)).transpose()?,
        req.per_km.map(|v| amount("per_km", v)).transpose()?,
        req.per_minute
            .map(|v| amount("per_minute", v))
            .transpose()?,
        req.minimum_fare
            .map(|v| amount("minimum_fare", v))
            .transpose()?,
        req.cancellation_fee
            .map(|v| amount("cancellation_fee", v))
            .transpose()?,
    ];
    let reason = required_reason(&req.reason)?;

    let mut tx = state.db.begin().await?;
    let locked: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM fare_rules WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    if locked.is_none() {
        return Err(ApiError::not_found());
    }
    let before = current_rule(&mut *tx, id)
        .await?
        .ok_or_else(|| vanished("fare rule version"))?;
    let old: Amounts = [
        before.base_fare,
        before.per_km,
        before.per_minute,
        before.minimum_fare,
        before.cancellation_fee,
    ];
    let mut new = old;
    for (slot, change) in new.iter_mut().zip(changes) {
        if let Some(v) = change {
            *slot = v;
        }
    }
    if new == old {
        tx.commit().await?;
        return Ok(Json(before));
    }
    let at = version_time(&mut tx).await?;
    sqlx::query("UPDATE fare_rule_versions SET valid_to = $2 WHERE id = $1")
        .bind(before.version_id)
        .bind(at)
        .execute(&mut *tx)
        .await?;
    insert_rule_version(&mut tx, id, new, at, staff.staff_id).await?;
    let rule = current_rule(&mut *tx, id)
        .await?
        .ok_or_else(|| vanished("fare rule version"))?;
    audit::record(
        &mut tx,
        &entry(
            &staff,
            "fare_rule.edit",
            "fare_rule",
            id.to_string(),
            Some(rule_json(&before)),
            rule_json(&rule),
            reason,
            &headers,
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(rule))
}

/// `GET /fare-rules/{id}/history`
#[utoipa::path(
    get,
    path = "/fare-rules/{id}/history",
    tag = "fares",
    operation_id = "fare_rule_history",
    summary = "List every version of a fare rule",
    description = "Newest first: the first is in force (`valid_to` null), the others are past versions with the time each was in force. Needs `fare_rule.edit` or `report.view`.",
    params(("id" = Uuid, Path, description = "The rule's id.")),
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The versions.", body = FareRuleHistory),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `fare_rule.edit` and `report.view`.", body = ErrorBody),
        (status = 404, description = "`not_found`: no such rule.", body = ErrorBody),
    )
)]
pub async fn fare_rule_history(
    State(state): State<AppState>,
    staff: StaffIdentity,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<FareRuleHistory>, ApiError> {
    staff.require_any(READ)?;
    let id = path(id)?;
    let versions: Vec<FareRule> = sqlx::query_as(concat!(
        rule_select!(),
        " WHERE r.id = $1 ORDER BY v.valid_from DESC, v.valid_to DESC NULLS FIRST"
    ))
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    if versions.is_empty() {
        return Err(ApiError::not_found());
    }
    Ok(Json(FareRuleHistory { versions }))
}

// --- Route price handlers ---

/// `GET /route-prices`
#[utoipa::path(
    get,
    path = "/route-prices",
    tag = "fares",
    operation_id = "route_prices_list",
    summary = "List the inter-state route prices in force",
    description = "The version in force of every route price; past versions are at `GET /route-prices/{id}/history`. Needs `fare_rule.edit` or `report.view`.",
    params(RoutePriceQuery),
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The prices.", body = RoutePriceList),
        (status = 400, description = "`bad_request`: a malformed query parameter.", body = ErrorBody),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `fare_rule.edit` and `report.view`.", body = ErrorBody),
    )
)]
pub async fn list_route_prices(
    State(state): State<AppState>,
    staff: StaffIdentity,
    q: Result<Query<RoutePriceQuery>, QueryRejection>,
) -> Result<Json<RoutePriceList>, ApiError> {
    staff.require_any(READ)?;
    let q = query(q)?;
    let route_prices: Vec<RoutePrice> = sqlx::query_as(concat!(
        route_price_select!(),
        " WHERE v.valid_to IS NULL
            AND ($1::uuid IS NULL OR p.vehicle_class_id = $1)
            AND ($2::uuid IS NULL OR p.route_id = $2)
          ORDER BY p.vehicle_class_id, p.route_id"
    ))
    .bind(q.vehicle_class_id)
    .bind(q.route_id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(RoutePriceList { route_prices }))
}

/// `POST /route-prices`
#[utoipa::path(
    post,
    path = "/route-prices",
    tag = "fares",
    operation_id = "route_price_create",
    summary = "Price a vehicle class on an inter-state route",
    description = "Creates the route price and its first version, in force at once. The class must be active and the route offered now. One price per class and route: a pair that has one is refused with 409 `route_price_exists` (`details.route_price_id`). Needs `fare_rule.edit`.",
    request_body = CreateRoutePriceRequest,
    security(("staff_session" = [])),
    responses(
        (status = 201, description = "Created.", body = RoutePrice),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `fare_rule.edit`.", body = ErrorBody),
        (status = 409, description = "`route_price_exists`: the class already has a price on this route.", body = ErrorBody),
        (status = 422, description = "`invalid_request`: a negative price, an unknown or inactive class, an unknown route or one not offered, or a bad reason (`details.fields`).", body = ErrorBody),
    )
)]
pub async fn create_route_price(
    State(state): State<AppState>,
    staff: StaffIdentity,
    headers: HeaderMap,
    req: Result<Json<CreateRoutePriceRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<RoutePrice>), ApiError> {
    staff.require(Permission::FareRuleEdit)?;
    let req = body(req)?;
    let price = amount("price", req.price)?;
    let reason = required_reason(&req.reason)?;

    let mut tx = state.db.begin().await?;
    check_class_active(&mut tx, req.vehicle_class_id).await?;
    let offered: Option<bool> = sqlx::query_scalar(
        "SELECT r.active AND (SELECT count(*) FROM service_states s
                              WHERE s.state_code IN (r.from_state, r.to_state) AND s.served) = 2
         FROM service_routes r WHERE r.id = $1",
    )
    .bind(req.route_id)
    .fetch_optional(&mut *tx)
    .await?;
    match offered {
        None => return Err(invalid("route_id", "unknown", "No route has this id.")),
        Some(false) => {
            return Err(invalid(
                "route_id",
                "not_offered",
                "This route is not offered. Activate it and serve both states first.",
            ));
        }
        Some(true) => {}
    }
    let id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO route_prices (vehicle_class_id, route_id) VALUES ($1, $2)
         ON CONFLICT (vehicle_class_id, route_id) DO NOTHING RETURNING id",
    )
    .bind(req.vehicle_class_id)
    .bind(req.route_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(id) = id else {
        let existing: Uuid = sqlx::query_scalar(
            "SELECT id FROM route_prices WHERE vehicle_class_id = $1 AND route_id = $2",
        )
        .bind(req.vehicle_class_id)
        .bind(req.route_id)
        .fetch_one(&mut *tx)
        .await?;
        return Err(conflict(
            "route_price_exists",
            "This vehicle class already has a price on this route. Change it instead.",
        )
        .with_details(json!({"route_price_id": existing})));
    };
    let at = version_time(&mut tx).await?;
    insert_route_price_version(&mut tx, id, price, at, staff.staff_id).await?;
    let route_price = current_route_price(&mut *tx, id)
        .await?
        .ok_or_else(|| vanished("route price"))?;
    audit::record(
        &mut tx,
        &entry(
            &staff,
            "fare_rule.route_price_create",
            "route_price",
            id.to_string(),
            None,
            route_price_json(&route_price),
            reason,
            &headers,
        ),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(route_price)))
}

/// `PATCH /route-prices/{id}`
#[utoipa::path(
    patch,
    path = "/route-prices/{id}",
    tag = "fares",
    operation_id = "route_price_edit",
    summary = "Change an inter-state route price",
    description = "Ends the version in force and starts a new one at the same instant. Bookings already priced keep the version they recorded. Setting the price it already has creates no version and writes no audit entry. Needs `fare_rule.edit`.",
    params(("id" = Uuid, Path, description = "The route price's id.")),
    request_body = EditRoutePriceRequest,
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The new version (or the current one, if nothing changed).", body = RoutePrice),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `fare_rule.edit`.", body = ErrorBody),
        (status = 404, description = "`not_found`: no such route price.", body = ErrorBody),
        (status = 422, description = "`invalid_request`: a negative price or a bad reason.", body = ErrorBody),
    )
)]
pub async fn edit_route_price(
    State(state): State<AppState>,
    staff: StaffIdentity,
    headers: HeaderMap,
    id: Result<Path<Uuid>, PathRejection>,
    req: Result<Json<EditRoutePriceRequest>, JsonRejection>,
) -> Result<Json<RoutePrice>, ApiError> {
    staff.require(Permission::FareRuleEdit)?;
    let id = path(id)?;
    let req = body(req)?;
    let price = amount("price", req.price)?;
    let reason = required_reason(&req.reason)?;

    let mut tx = state.db.begin().await?;
    let locked: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM route_prices WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    if locked.is_none() {
        return Err(ApiError::not_found());
    }
    let before = current_route_price(&mut *tx, id)
        .await?
        .ok_or_else(|| vanished("route price version"))?;
    if price == before.price {
        tx.commit().await?;
        return Ok(Json(before));
    }
    let at = version_time(&mut tx).await?;
    sqlx::query("UPDATE route_price_versions SET valid_to = $2 WHERE id = $1")
        .bind(before.version_id)
        .bind(at)
        .execute(&mut *tx)
        .await?;
    insert_route_price_version(&mut tx, id, price, at, staff.staff_id).await?;
    let route_price = current_route_price(&mut *tx, id)
        .await?
        .ok_or_else(|| vanished("route price version"))?;
    audit::record(
        &mut tx,
        &entry(
            &staff,
            "fare_rule.route_price_edit",
            "route_price",
            id.to_string(),
            Some(route_price_json(&before)),
            route_price_json(&route_price),
            reason,
            &headers,
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(route_price))
}

/// `GET /route-prices/{id}/history`
#[utoipa::path(
    get,
    path = "/route-prices/{id}/history",
    tag = "fares",
    operation_id = "route_price_history",
    summary = "List every version of an inter-state route price",
    description = "Newest first: the first is in force (`valid_to` null), the others are past versions. Needs `fare_rule.edit` or `report.view`.",
    params(("id" = Uuid, Path, description = "The route price's id.")),
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The versions.", body = RoutePriceHistory),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `fare_rule.edit` and `report.view`.", body = ErrorBody),
        (status = 404, description = "`not_found`: no such route price.", body = ErrorBody),
    )
)]
pub async fn route_price_history(
    State(state): State<AppState>,
    staff: StaffIdentity,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<RoutePriceHistory>, ApiError> {
    staff.require_any(READ)?;
    let id = path(id)?;
    let versions: Vec<RoutePrice> = sqlx::query_as(concat!(
        route_price_select!(),
        " WHERE p.id = $1 ORDER BY v.valid_from DESC, v.valid_to DESC NULLS FIRST"
    ))
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    if versions.is_empty() {
        return Err(ApiError::not_found());
    }
    Ok(Json(RoutePriceHistory { versions }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_keys_are_lowercase_identifiers() {
        assert_eq!(class_key(" sedan ").unwrap(), "sedan");
        assert_eq!(class_key("suv_7").unwrap(), "suv_7");
        for bad in ["", "Sedan", "7seater", "mini-van", "a b", &"a".repeat(51)] {
            assert!(class_key(bad).is_err(), "{bad:?} is refused");
        }
    }

    #[test]
    fn amounts_must_not_be_negative() {
        assert_eq!(amount("price", 0).unwrap(), 0);
        assert_eq!(amount("price", 150_000).unwrap(), 150_000);
        let e = amount("price", -1).unwrap_err();
        assert_eq!(e.status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[test]
    fn seats_are_between_1_and_100() {
        assert!(seats(0).is_err());
        assert!(seats(101).is_err());
        assert_eq!(seats(4).unwrap(), 4);
    }
}
