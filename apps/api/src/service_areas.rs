//! Service areas (TASK-007; FT-068; FR-028): where Chitty operates, chosen from imported
//! official boundaries ([`crate::boundaries`]) without drawing maps.
//!
//! - `GET /admin-areas`: the imported states and LGAs.
//! - `PATCH /service-areas/states/{code}`: whether a state is served.
//! - `GET`/`POST /service-areas/cities`, `PATCH /service-areas/cities/{id}`: a city is a named
//!   group of LGAs of one state, and its boundary is the union of theirs. An LGA is in at most
//!   one active city.
//! - `GET`/`POST /service-areas/routes`, `PATCH /service-areas/routes/{id}`: inter-state
//!   routes, one per ordered pair of served states.
//!
//! Reading needs `service_area.edit` or `fare_rule.edit`; changing needs `service_area.edit`
//! and a reason, recorded with the change in its audit entry. Nothing is deleted: cities and
//! routes are deactivated.
//!
//! Other modules ask [`city_at`] which served city a point is in, and [`route`] whether an
//! inter-state route is offered (the M1 J-10 wave contract; used by fare rules and bookings).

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
    audit::{self, AuditEntry},
    auth::{Permission, StaffIdentity, sign_in::request_id},
    error::{ApiError, ErrorBody, code_for_status},
    staff::{body, conflict, invalid, required_reason},
    state::AppState,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin-areas", get(list_admin_areas))
        .route("/service-areas/states/{code}", patch(edit_state))
        .route("/service-areas/cities", get(list_cities).post(create_city))
        .route("/service-areas/cities/{id}", patch(edit_city))
        .route("/service-areas/routes", get(list_routes).post(create_route))
        .route("/service-areas/routes/{id}", patch(edit_route))
}

/// Who may read service areas: those who change them, and those who price them.
const READ: &[Permission] = &[Permission::ServiceAreaEdit, Permission::FareRuleEdit];

const CITY_NAME_MAX_LENGTH: usize = 100;

/// Key of the transaction-level advisory lock taken by every change to cities, so the "one
/// active city per LGA" and name checks see every committed change.
const CITY_LOCK: i64 = 0x4349_5459_0000; // "CITY\0\0"

// SQL fragments; literals, so queries are built with `concat!`.

/// The columns of [`AdminArea`]; `$1` says whether to include geometry.
macro_rules! area_select {
    () => {
        "SELECT a.code, a.name, a.level, a.parent_code,
            CASE WHEN a.level = 'state' THEN COALESCE(s.served, false) END AS served,
            CASE WHEN $1 THEN ST_AsGeoJSON(a.boundary)::jsonb END AS geometry
         FROM admin_areas a LEFT JOIN service_states s ON s.state_code = a.code"
    };
}

/// The columns of [`City`]; `$1` says whether to include the boundary.
macro_rules! city_select {
    () => {
        "SELECT c.id, c.name, c.state_code, c.active, c.created_at, c.updated_at,
            c.active AND EXISTS (SELECT 1 FROM service_states s
                                 WHERE s.state_code = c.state_code AND s.served) AS served,
            COALESCE(array_agg(l.lga_code ORDER BY l.lga_code)
                     FILTER (WHERE l.lga_code IS NOT NULL), '{}') AS lga_codes,
            CASE WHEN $1 THEN ST_AsGeoJSON(c.boundary)::jsonb END AS boundary
         FROM service_cities c LEFT JOIN service_city_lgas l ON l.city_id = c.id"
    };
}

/// The columns of [`Route`].
macro_rules! route_select {
    () => {
        "SELECT r.id, r.from_state, r.to_state, r.active, r.created_at, r.updated_at,
            r.active AND (SELECT count(*) FROM service_states s
                          WHERE s.state_code IN (r.from_state, r.to_state) AND s.served) = 2
                AS offered
         FROM service_routes r"
    };
}

// --- Wave contract ---

/// A city that is served now: active, in a served state.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct ServedCity {
    pub id: Uuid,
    pub name: String,
    pub state_code: String,
}

/// The served city containing the point (WGS 84 longitude and latitude), if any. Inactive
/// cities and cities of unserved states are ignored. A point on the border of two cities
/// gets the first by name.
pub async fn city_at<'e>(
    db: impl PgExecutor<'e>,
    lon: f64,
    lat: f64,
) -> Result<Option<ServedCity>, sqlx::Error> {
    sqlx::query_as(
        "SELECT c.id, c.name, c.state_code FROM service_cities c
         JOIN service_states s ON s.state_code = c.state_code AND s.served
         WHERE c.active AND ST_Covers(c.boundary, ST_SetSRID(ST_MakePoint($1, $2), 4326))
         ORDER BY c.name, c.id LIMIT 1",
    )
    .bind(lon)
    .bind(lat)
    .fetch_optional(db)
    .await
}

/// The route offered from `from_state` to `to_state` (state codes, e.g. `NG-LA`): active,
/// with both states served. The reverse direction is a different route.
pub async fn route<'e>(
    db: impl PgExecutor<'e>,
    from_state: &str,
    to_state: &str,
) -> Result<Option<Route>, sqlx::Error> {
    let route: Option<Route> = sqlx::query_as(concat!(
        route_select!(),
        " WHERE r.from_state = $1 AND r.to_state = $2"
    ))
    .bind(from_state)
    .bind(to_state)
    .fetch_optional(db)
    .await?;
    Ok(route.filter(|r| r.offered))
}

// --- Requests and responses ---

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminAreaQuery {
    /// `state` or `lga`; both when omitted.
    pub level: Option<String>,
    /// Only the LGAs of this state, by code, e.g. `NG-LA`.
    pub state: Option<String>,
    /// Add each area's boundary as a GeoJSON MultiPolygon.
    #[serde(default)]
    pub geometry: bool,
}

/// An imported state or local government area.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct AdminArea {
    /// ISO 3166-2 code for states (e.g. `NG-LA`); the geoBoundaries shape id for LGAs.
    #[schema(example = "NG-LA")]
    pub code: String,
    #[schema(example = "Lagos")]
    pub name: String,
    /// `state` or `lga`.
    #[schema(example = "state")]
    pub level: String,
    /// The state of an LGA; null for states.
    pub parent_code: Option<String>,
    /// Whether a state is served; null for LGAs.
    pub served: Option<bool>,
    /// The boundary as a GeoJSON MultiPolygon (SRID 4326), only with `geometry=true`.
    /// Credit geoBoundaries (CC BY 4.0) wherever it is shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<Object>)]
    pub geometry: Option<Value>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AdminAreaList {
    /// States first, then LGAs, each by name.
    pub areas: Vec<AdminArea>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EditStateRequest {
    pub served: bool,
    /// Why, recorded in the audit entry. Required, at most 1000 characters.
    #[schema(example = "Launching in Lagos")]
    pub reason: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CityQuery {
    /// Only the cities of this state, by code.
    pub state: Option<String>,
    /// Add each city's boundary (the union of its LGAs) as a GeoJSON MultiPolygon.
    #[serde(default)]
    pub geometry: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateCityRequest {
    #[schema(example = "Lagos")]
    pub name: String,
    #[schema(example = "NG-LA")]
    pub state_code: String,
    /// LGA codes, all in `state_code` and in no other active city.
    pub lga_codes: Vec<String>,
    /// Why, recorded in the audit entry. Required, at most 1000 characters.
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EditCityRequest {
    /// A new name; unchanged when omitted.
    pub name: Option<String>,
    /// The city's LGAs, replacing the current ones; unchanged when omitted.
    pub lga_codes: Option<Vec<String>>,
    /// `false` deactivates the city, `true` reactivates it; unchanged when omitted.
    pub active: Option<bool>,
    /// Why, recorded in the audit entry. Required, at most 1000 characters.
    pub reason: String,
}

/// A city: a named group of LGAs of one state.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct City {
    pub id: Uuid,
    #[schema(example = "Lagos")]
    pub name: String,
    #[schema(example = "NG-LA")]
    pub state_code: String,
    /// Its LGAs' codes, sorted.
    pub lga_codes: Vec<String>,
    /// False once deactivated.
    pub active: bool,
    /// Whether it is served now: active and in a served state.
    pub served: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// The union of its LGAs as a GeoJSON MultiPolygon (SRID 4326), only with
    /// `geometry=true`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<Object>)]
    pub boundary: Option<Value>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CityList {
    /// Every city, deactivated ones included, by state and name.
    pub cities: Vec<City>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateRouteRequest {
    /// Both states must be served.
    #[schema(example = "NG-LA")]
    pub from_state: String,
    #[schema(example = "NG-OY")]
    pub to_state: String,
    /// Why, recorded in the audit entry. Required, at most 1000 characters.
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EditRouteRequest {
    /// `false` deactivates the route, `true` reactivates it (both states must be served).
    pub active: bool,
    /// Why, recorded in the audit entry. Required, at most 1000 characters.
    pub reason: String,
}

/// An inter-state route from one state to another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema, sqlx::FromRow)]
pub struct Route {
    pub id: Uuid,
    #[schema(example = "NG-LA")]
    pub from_state: String,
    #[schema(example = "NG-OY")]
    pub to_state: String,
    /// False once deactivated.
    pub active: bool,
    /// Whether it is offered now: active, with both states served.
    pub offered: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RouteList {
    /// Every route, deactivated ones included, by origin and destination.
    pub routes: Vec<Route>,
}

// --- Helpers ---

fn rejection(status: StatusCode, text: String) -> ApiError {
    ApiError::new(status, code_for_status(status), text)
}

pub(crate) fn path<T>(r: Result<Path<T>, PathRejection>) -> Result<T, ApiError> {
    r.map(|Path(v)| v)
        .map_err(|e| rejection(e.status(), e.body_text()))
}

pub(crate) fn query<T>(r: Result<Query<T>, QueryRejection>) -> Result<T, ApiError> {
    r.map(|Query(v)| v)
        .map_err(|e| rejection(e.status(), e.body_text()))
}

/// An audit entry by `staff` with a reason and the request's id.
#[allow(clippy::too_many_arguments)]
pub(crate) fn entry<'a>(
    staff: &StaffIdentity,
    action: &'a str,
    record_type: &'a str,
    record_id: String,
    before: Option<Value>,
    after: Value,
    reason: String,
    headers: &HeaderMap,
) -> AuditEntry<'a> {
    AuditEntry {
        staff_id: Some(staff.staff_id),
        action,
        record_type,
        record_id,
        before,
        after: Some(after),
        reason: Some(reason),
        request_id: request_id(headers),
    }
}

/// Whether `code` is an imported state.
async fn is_state(tx: &mut Transaction<'_, Postgres>, code: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM admin_areas WHERE code = $1 AND level = 'state')",
    )
    .bind(code)
    .fetch_one(&mut **tx)
    .await
}

async fn is_served(tx: &mut Transaction<'_, Postgres>, code: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM service_states WHERE state_code = $1 AND served)",
    )
    .bind(code)
    .fetch_one(&mut **tx)
    .await
}

async fn load_city<'e>(db: impl PgExecutor<'e>, id: Uuid) -> Result<Option<City>, sqlx::Error> {
    sqlx::query_as(concat!(city_select!(), " WHERE c.id = $2 GROUP BY c.id"))
        .bind(false)
        .bind(id)
        .fetch_optional(db)
        .await
}

async fn load_route<'e>(db: impl PgExecutor<'e>, id: Uuid) -> Result<Option<Route>, sqlx::Error> {
    sqlx::query_as(concat!(route_select!(), " WHERE r.id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub(crate) fn vanished(what: &str) -> ApiError {
    ApiError::internal(format!("{what} vanished inside its own transaction"))
}

fn city_json(c: &City) -> Value {
    json!({"name": c.name, "state_code": c.state_code, "lga_codes": c.lga_codes, "active": c.active})
}

fn city_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > CITY_NAME_MAX_LENGTH {
        return Err(invalid(
            "name",
            "length",
            "The name must have between 1 and 100 characters.",
        ));
    }
    Ok(name.to_string())
}

fn city_name_taken() -> ApiError {
    conflict(
        "city_name_taken",
        "An active city of this state already has this name.",
    )
}

/// Trimmed, sorted and without duplicates; 422 when empty.
fn lga_list(codes: &[String]) -> Result<Vec<String>, ApiError> {
    let mut codes: Vec<String> = codes
        .iter()
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .collect();
    codes.sort();
    codes.dedup();
    if codes.is_empty() {
        return Err(invalid(
            "lga_codes",
            "required",
            "Choose at least one local government area.",
        ));
    }
    Ok(codes)
}

/// 422 unless every code is an LGA of `state_code`.
async fn check_lgas_in_state(
    tx: &mut Transaction<'_, Postgres>,
    state_code: &str,
    codes: &[String],
) -> Result<(), ApiError> {
    let wrong: Vec<String> = sqlx::query_scalar(
        "SELECT t.code FROM unnest($1::text[]) AS t(code)
         WHERE NOT EXISTS (SELECT 1 FROM admin_areas a
                           WHERE a.code = t.code AND a.level = 'lga' AND a.parent_code = $2)
         ORDER BY t.code",
    )
    .bind(codes)
    .bind(state_code)
    .fetch_all(&mut **tx)
    .await?;
    if wrong.is_empty() {
        return Ok(());
    }
    Err(ApiError::new(
        StatusCode::UNPROCESSABLE_ENTITY,
        "invalid_request",
        "Every local government area must be in the city's state.",
    )
    .with_details(json!({"fields": {"lga_codes": "not_in_state"}, "lga_codes": wrong})))
}

/// 409 `lga_in_other_city` when an LGA is in an active city other than `except`.
async fn check_lgas_free(
    tx: &mut Transaction<'_, Postgres>,
    codes: &[String],
    except: Option<Uuid>,
) -> Result<(), ApiError> {
    let taken: Vec<(String, Uuid, String)> = sqlx::query_as(
        "SELECT l.lga_code, c.id, c.name FROM service_city_lgas l
         JOIN service_cities c ON c.id = l.city_id
         WHERE l.city_active AND l.lga_code = ANY($1) AND c.id IS DISTINCT FROM $2
         ORDER BY l.lga_code",
    )
    .bind(codes)
    .bind(except)
    .fetch_all(&mut **tx)
    .await?;
    if taken.is_empty() {
        return Ok(());
    }
    let lgas: Vec<Value> = taken
        .iter()
        .map(|(lga, id, name)| json!({"lga_code": lga, "city_id": id, "city_name": name}))
        .collect();
    Err(conflict(
        "lga_in_other_city",
        "A local government area is already in another active city.",
    )
    .with_details(json!({"lgas": lgas})))
}

/// Replaces the city's LGAs and recomputes its boundary.
async fn set_city_lgas(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    codes: &[String],
    active: bool,
) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM service_city_lgas WHERE city_id = $1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    let inserted = sqlx::query(
        "INSERT INTO service_city_lgas (city_id, lga_code, city_active)
         SELECT $1, unnest($2::text[]), $3",
    )
    .bind(id)
    .bind(codes)
    .bind(active)
    .execute(&mut **tx)
    .await;
    match inserted {
        Ok(_) => {}
        // Only reachable if the checks above were bypassed; the index is the last word.
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return Err(conflict(
                "lga_in_other_city",
                "A local government area is already in another active city.",
            ));
        }
        Err(e) => return Err(e.into()),
    }
    sqlx::query(
        "UPDATE service_cities SET boundary = (
             SELECT ST_Multi(ST_CollectionExtract(ST_Union(boundary), 3))
             FROM admin_areas WHERE code = ANY($2))
         WHERE id = $1",
    )
    .bind(id)
    .bind(codes)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn lock_cities(tx: &mut Transaction<'_, Postgres>) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(CITY_LOCK)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

fn state_not_served(field: &'static str) -> ApiError {
    invalid(
        field,
        "not_served",
        "Both states of a route must be served. Mark the state served first.",
    )
}

// --- Handlers ---

/// `GET /admin-areas`
#[utoipa::path(
    get,
    path = "/admin-areas",
    tag = "service-areas",
    operation_id = "admin_areas_list",
    summary = "List the imported states and local government areas",
    description = "The official boundaries imported with `api import-boundaries` (geoBoundaries, CC BY 4.0: credit it wherever boundaries are shown). `state=<code>` lists that state's LGAs. `geometry=true` adds each boundary as GeoJSON, which is large for LGAs. Needs `service_area.edit` or `fare_rule.edit`.",
    params(AdminAreaQuery),
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The areas.", body = AdminAreaList),
        (status = 400, description = "`bad_request`: a malformed query parameter.", body = ErrorBody),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `service_area.edit` and `fare_rule.edit`.", body = ErrorBody),
        (status = 422, description = "`invalid_request`: `level` is not `state` or `lga`.", body = ErrorBody),
    )
)]
pub async fn list_admin_areas(
    State(state): State<AppState>,
    staff: StaffIdentity,
    q: Result<Query<AdminAreaQuery>, QueryRejection>,
) -> Result<Json<AdminAreaList>, ApiError> {
    staff.require_any(READ)?;
    let q = query(q)?;
    if let Some(level) = q.level.as_deref()
        && !matches!(level, "state" | "lga")
    {
        return Err(invalid(
            "level",
            "unknown",
            "The level must be state or lga.",
        ));
    }
    let areas: Vec<AdminArea> = sqlx::query_as(concat!(
        area_select!(),
        " WHERE ($2::text IS NULL OR a.level = $2) AND ($3::text IS NULL OR a.parent_code = $3)
          ORDER BY a.level DESC, a.name, a.code"
    ))
    .bind(q.geometry)
    .bind(&q.level)
    .bind(&q.state)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(AdminAreaList { areas }))
}

/// `PATCH /service-areas/states/{code}`
#[utoipa::path(
    patch,
    path = "/service-areas/states/{code}",
    tag = "service-areas",
    operation_id = "service_area_state_edit",
    summary = "Mark a state served or not served",
    description = "Cities are served only while their state is, and routes only while both their states are; unserving a state keeps its cities and routes, which are offered again once it is served. Setting the value it already has changes nothing and writes no audit entry. Needs `service_area.edit`.",
    params(("code" = String, Path, description = "The state's code, e.g. `NG-LA`.")),
    request_body = EditStateRequest,
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The state.", body = AdminArea),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `service_area.edit`.", body = ErrorBody),
        (status = 404, description = "`not_found`: no imported state has this code.", body = ErrorBody),
        (status = 422, description = "`invalid_request`: the reason is missing or too long.", body = ErrorBody),
    )
)]
pub async fn edit_state(
    State(state): State<AppState>,
    staff: StaffIdentity,
    headers: HeaderMap,
    code: Result<Path<String>, PathRejection>,
    req: Result<Json<EditStateRequest>, JsonRejection>,
) -> Result<Json<AdminArea>, ApiError> {
    staff.require(Permission::ServiceAreaEdit)?;
    let code = path(code)?;
    let req = body(req)?;
    let reason = required_reason(&req.reason)?;

    let mut tx = state.db.begin().await?;
    if !is_state(&mut tx, &code).await? {
        return Err(ApiError::not_found());
    }
    let before: Option<bool> =
        sqlx::query_scalar("SELECT served FROM service_states WHERE state_code = $1 FOR UPDATE")
            .bind(&code)
            .fetch_optional(&mut *tx)
            .await?;
    let before = before.unwrap_or(false);
    if before != req.served {
        sqlx::query(
            "INSERT INTO service_states (state_code, served) VALUES ($1, $2)
             ON CONFLICT (state_code) DO UPDATE SET served = EXCLUDED.served",
        )
        .bind(&code)
        .bind(req.served)
        .execute(&mut *tx)
        .await?;
        audit::record(
            &mut tx,
            &entry(
                &staff,
                "service_area.state_edit",
                "service_state",
                code.clone(),
                Some(json!({"served": before})),
                json!({"served": req.served}),
                reason,
                &headers,
            ),
        )
        .await?;
    }
    let area: AdminArea = sqlx::query_as(concat!(area_select!(), " WHERE a.code = $2"))
        .bind(false)
        .bind(&code)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(area))
}

/// `GET /service-areas/cities`
#[utoipa::path(
    get,
    path = "/service-areas/cities",
    tag = "service-areas",
    operation_id = "service_area_cities_list",
    summary = "List cities with their local government areas",
    description = "Every city, deactivated ones included. `geometry=true` adds each city's boundary (the union of its LGAs). Needs `service_area.edit` or `fare_rule.edit`.",
    params(CityQuery),
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The cities.", body = CityList),
        (status = 400, description = "`bad_request`: a malformed query parameter.", body = ErrorBody),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `service_area.edit` and `fare_rule.edit`.", body = ErrorBody),
    )
)]
pub async fn list_cities(
    State(state): State<AppState>,
    staff: StaffIdentity,
    q: Result<Query<CityQuery>, QueryRejection>,
) -> Result<Json<CityList>, ApiError> {
    staff.require_any(READ)?;
    let q = query(q)?;
    let cities: Vec<City> = sqlx::query_as(concat!(
        city_select!(),
        " WHERE ($2::text IS NULL OR c.state_code = $2)
          GROUP BY c.id ORDER BY c.state_code, lower(c.name), c.id"
    ))
    .bind(q.geometry)
    .bind(&q.state)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(CityList { cities }))
}

/// `POST /service-areas/cities`
#[utoipa::path(
    post,
    path = "/service-areas/cities",
    tag = "service-areas",
    operation_id = "service_area_city_create",
    summary = "Create a city from local government areas",
    description = "A city is a named group of LGAs of one state; its boundary is the union of theirs. Every LGA must be in the city's state (422) and in no other active city (409 `lga_in_other_city`, naming the city in `details.lgas`). It is served once its state is. Needs `service_area.edit`.",
    request_body = CreateCityRequest,
    security(("staff_session" = [])),
    responses(
        (status = 201, description = "Created.", body = City),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `service_area.edit`.", body = ErrorBody),
        (status = 409, description = "`lga_in_other_city` or `city_name_taken` (an active city of the state has the name).", body = ErrorBody),
        (status = 422, description = "`invalid_request`: bad name, unknown state, no LGAs, an LGA not in the state (`details.lga_codes`) or a bad reason.", body = ErrorBody),
    )
)]
pub async fn create_city(
    State(state): State<AppState>,
    staff: StaffIdentity,
    headers: HeaderMap,
    req: Result<Json<CreateCityRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<City>), ApiError> {
    staff.require(Permission::ServiceAreaEdit)?;
    let req = body(req)?;
    let name = city_name(&req.name)?;
    let state_code = req.state_code.trim();
    let lgas = lga_list(&req.lga_codes)?;
    let reason = required_reason(&req.reason)?;

    let mut tx = state.db.begin().await?;
    lock_cities(&mut tx).await?;
    if !is_state(&mut tx, state_code).await? {
        return Err(invalid(
            "state_code",
            "unknown",
            "No imported state has this code.",
        ));
    }
    check_lgas_in_state(&mut tx, state_code, &lgas).await?;
    check_lgas_free(&mut tx, &lgas, None).await?;
    let id: Uuid = match sqlx::query_scalar(
        "INSERT INTO service_cities (name, state_code, boundary)
         SELECT $1, $2, ST_Multi(ST_CollectionExtract(ST_Union(boundary), 3))
         FROM admin_areas WHERE code = ANY($3)
         RETURNING id",
    )
    .bind(&name)
    .bind(state_code)
    .bind(&lgas)
    .fetch_one(&mut *tx)
    .await
    {
        Ok(id) => id,
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return Err(city_name_taken());
        }
        Err(e) => return Err(e.into()),
    };
    set_city_lgas(&mut tx, id, &lgas, true).await?;
    let city = load_city(&mut *tx, id)
        .await?
        .ok_or_else(|| vanished("city"))?;
    audit::record(
        &mut tx,
        &entry(
            &staff,
            "service_area.city_create",
            "service_city",
            id.to_string(),
            None,
            city_json(&city),
            reason,
            &headers,
        ),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(city)))
}

/// `PATCH /service-areas/cities/{id}`
#[utoipa::path(
    patch,
    path = "/service-areas/cities/{id}",
    tag = "service-areas",
    operation_id = "service_area_city_edit",
    summary = "Rename a city, change its local government areas, or deactivate it",
    description = "Changes only the fields given. Changing the LGAs recomputes the boundary. Deactivating frees its LGAs for other cities; reactivating checks again that none is in another active city. Changing nothing writes no audit entry. Needs `service_area.edit`.",
    params(("id" = Uuid, Path, description = "The city's id.")),
    request_body = EditCityRequest,
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The city.", body = City),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `service_area.edit`.", body = ErrorBody),
        (status = 404, description = "`not_found`: no such city.", body = ErrorBody),
        (status = 409, description = "`lga_in_other_city` or `city_name_taken`.", body = ErrorBody),
        (status = 422, description = "`invalid_request`: bad name, no LGAs, an LGA not in the state or a bad reason.", body = ErrorBody),
    )
)]
pub async fn edit_city(
    State(state): State<AppState>,
    staff: StaffIdentity,
    headers: HeaderMap,
    id: Result<Path<Uuid>, PathRejection>,
    req: Result<Json<EditCityRequest>, JsonRejection>,
) -> Result<Json<City>, ApiError> {
    staff.require(Permission::ServiceAreaEdit)?;
    let id = path(id)?;
    let req = body(req)?;
    let name = req.name.as_deref().map(city_name).transpose()?;
    let lgas = req.lga_codes.as_deref().map(lga_list).transpose()?;
    let reason = required_reason(&req.reason)?;

    let mut tx = state.db.begin().await?;
    lock_cities(&mut tx).await?;
    let before = load_city(&mut *tx, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let name = name.unwrap_or_else(|| before.name.clone());
    let lgas = lgas.unwrap_or_else(|| before.lga_codes.clone());
    let active = req.active.unwrap_or(before.active);
    if name == before.name && lgas == before.lga_codes && active == before.active {
        tx.commit().await?;
        return Ok(Json(before));
    }
    if lgas != before.lga_codes {
        check_lgas_in_state(&mut tx, &before.state_code, &lgas).await?;
    }
    if active {
        check_lgas_free(&mut tx, &lgas, Some(id)).await?;
    }
    match sqlx::query("UPDATE service_cities SET name = $2, active = $3 WHERE id = $1")
        .bind(id)
        .bind(&name)
        .bind(active)
        .execute(&mut *tx)
        .await
    {
        Ok(_) => {}
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return Err(city_name_taken());
        }
        Err(e) => return Err(e.into()),
    }
    set_city_lgas(&mut tx, id, &lgas, active).await?;
    let city = load_city(&mut *tx, id)
        .await?
        .ok_or_else(|| vanished("city"))?;
    audit::record(
        &mut tx,
        &entry(
            &staff,
            "service_area.city_edit",
            "service_city",
            id.to_string(),
            Some(city_json(&before)),
            city_json(&city),
            reason,
            &headers,
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(city))
}

/// `GET /service-areas/routes`
#[utoipa::path(
    get,
    path = "/service-areas/routes",
    tag = "service-areas",
    operation_id = "service_area_routes_list",
    summary = "List inter-state routes",
    description = "Every route, deactivated ones included; `offered` says whether it can be booked now. Needs `service_area.edit` or `fare_rule.edit`.",
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The routes.", body = RouteList),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `service_area.edit` and `fare_rule.edit`.", body = ErrorBody),
    )
)]
pub async fn list_routes(
    State(state): State<AppState>,
    staff: StaffIdentity,
) -> Result<Json<RouteList>, ApiError> {
    staff.require_any(READ)?;
    let routes: Vec<Route> = sqlx::query_as(concat!(
        route_select!(),
        " ORDER BY r.from_state, r.to_state"
    ))
    .fetch_all(&state.db)
    .await?;
    Ok(Json(RouteList { routes }))
}

/// `POST /service-areas/routes`
#[utoipa::path(
    post,
    path = "/service-areas/routes",
    tag = "service-areas",
    operation_id = "service_area_route_create",
    summary = "Offer an inter-state route",
    description = "One route per ordered pair of served states: the reverse direction is a separate route. A pair that already has a route, active or not, is refused with 409 `route_exists` (`details.route_id`); reactivate it instead. Needs `service_area.edit`.",
    request_body = CreateRouteRequest,
    security(("staff_session" = [])),
    responses(
        (status = 201, description = "Created.", body = Route),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `service_area.edit`.", body = ErrorBody),
        (status = 409, description = "`route_exists`: the pair already has a route.", body = ErrorBody),
        (status = 422, description = "`invalid_request`: unknown, identical or unserved states, or a bad reason (`details.fields`).", body = ErrorBody),
    )
)]
pub async fn create_route(
    State(state): State<AppState>,
    staff: StaffIdentity,
    headers: HeaderMap,
    req: Result<Json<CreateRouteRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<Route>), ApiError> {
    staff.require(Permission::ServiceAreaEdit)?;
    let req = body(req)?;
    let from = req.from_state.trim();
    let to = req.to_state.trim();
    let reason = required_reason(&req.reason)?;
    if from == to {
        return Err(invalid(
            "to_state",
            "same_state",
            "A route goes from one state to another.",
        ));
    }

    let mut tx = state.db.begin().await?;
    for (field, code) in [("from_state", from), ("to_state", to)] {
        if !is_state(&mut tx, code).await? {
            return Err(invalid(
                field,
                "unknown",
                "No imported state has this code.",
            ));
        }
        if !is_served(&mut tx, code).await? {
            return Err(state_not_served(field));
        }
    }
    let id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO service_routes (from_state, to_state) VALUES ($1, $2)
         ON CONFLICT (from_state, to_state) DO NOTHING RETURNING id",
    )
    .bind(from)
    .bind(to)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(id) = id else {
        let existing: Uuid = sqlx::query_scalar(
            "SELECT id FROM service_routes WHERE from_state = $1 AND to_state = $2",
        )
        .bind(from)
        .bind(to)
        .fetch_one(&mut *tx)
        .await?;
        return Err(conflict(
            "route_exists",
            "This route already exists. Reactivate it instead.",
        )
        .with_details(json!({"route_id": existing})));
    };
    let route = load_route(&mut *tx, id)
        .await?
        .ok_or_else(|| vanished("route"))?;
    audit::record(
        &mut tx,
        &entry(
            &staff,
            "service_area.route_create",
            "service_route",
            id.to_string(),
            None,
            json!({"from_state": from, "to_state": to, "active": true}),
            reason,
            &headers,
        ),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(route)))
}

/// `PATCH /service-areas/routes/{id}`
#[utoipa::path(
    patch,
    path = "/service-areas/routes/{id}",
    tag = "service-areas",
    operation_id = "service_area_route_edit",
    summary = "Deactivate or reactivate an inter-state route",
    description = "Reactivating needs both states served. Setting the value it already has changes nothing and writes no audit entry. Needs `service_area.edit`.",
    params(("id" = Uuid, Path, description = "The route's id.")),
    request_body = EditRouteRequest,
    security(("staff_session" = [])),
    responses(
        (status = 200, description = "The route.", body = Route),
        (status = 401, description = "`unauthenticated`: no valid session.", body = ErrorBody),
        (status = 403, description = "`forbidden`: lacks `service_area.edit`.", body = ErrorBody),
        (status = 404, description = "`not_found`: no such route.", body = ErrorBody),
        (status = 422, description = "`invalid_request`: a state is not served, or a bad reason.", body = ErrorBody),
    )
)]
pub async fn edit_route(
    State(state): State<AppState>,
    staff: StaffIdentity,
    headers: HeaderMap,
    id: Result<Path<Uuid>, PathRejection>,
    req: Result<Json<EditRouteRequest>, JsonRejection>,
) -> Result<Json<Route>, ApiError> {
    staff.require(Permission::ServiceAreaEdit)?;
    let id = path(id)?;
    let req = body(req)?;
    let reason = required_reason(&req.reason)?;

    let mut tx = state.db.begin().await?;
    let (from, to, active): (String, String, bool) = sqlx::query_as(
        "SELECT from_state, to_state, active FROM service_routes WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;
    if active != req.active {
        if req.active {
            for (field, code) in [("from_state", &from), ("to_state", &to)] {
                if !is_served(&mut tx, code).await? {
                    return Err(state_not_served(field));
                }
            }
        }
        sqlx::query("UPDATE service_routes SET active = $2 WHERE id = $1")
            .bind(id)
            .bind(req.active)
            .execute(&mut *tx)
            .await?;
        audit::record(
            &mut tx,
            &entry(
                &staff,
                "service_area.route_edit",
                "service_route",
                id.to_string(),
                Some(json!({"active": active})),
                json!({"active": req.active}),
                reason,
                &headers,
            ),
        )
        .await?;
    }
    let route = load_route(&mut *tx, id)
        .await?
        .ok_or_else(|| vanished("route"))?;
    tx.commit().await?;
    Ok(Json(route))
}
