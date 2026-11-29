//! Admins set vehicle classes, fare rules and route prices, versioned so bookings keep the
//! price they were made with (TASK-008; FT-065; FR-028; TC-010).
//! database: every test runs in its own throwaway database with the migrations applied
//! (#[sqlx::test]); Postgres from docker-compose.yml (DATABASE_URL via .cargo/config.toml).
//! Boundaries come from the synthetic fixtures in tests/fixtures: states NG-XA and NG-XB.

use std::time::Duration;

use api::{auth::session, boundaries, config::Config, fares, state::AppState};
use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chrono::{DateTime, Utc};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const STATES: &[u8] = include_bytes!("fixtures/boundaries-states.geojson");
const LGAS: &[u8] = include_bytes!("fixtures/boundaries-lgas.geojson");

fn config() -> Config {
    Config::from_lookup(|name| match name {
        "API_ENV" => Some("development".into()),
        _ => None,
    })
    .unwrap()
}

/// An active staff member whose only role holds `permissions`, with a session token.
async fn staff_with(db: &PgPool, permissions: &[&str]) -> String {
    // Role keys allow only `[a-z_]` (roles_key_check), so map the UUID's digits to letters.
    let suffix: String = Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .map(|c| match c.to_digit(10) {
            Some(d) => char::from(b'g' + d as u8),
            None => c,
        })
        .collect();
    let role = format!("test_{suffix}");
    sqlx::query("INSERT INTO roles (key, name) VALUES ($1, 'Test')")
        .bind(&role)
        .execute(db)
        .await
        .unwrap();
    for p in permissions {
        sqlx::query("INSERT INTO role_permissions (role_key, permission_key) VALUES ($1, $2)")
            .bind(&role)
            .bind(p)
            .execute(db)
            .await
            .unwrap();
    }
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO staff (email, name, status) VALUES ($1, 'Test Staff', 'active') RETURNING id",
    )
    .bind(format!("{role}@example.com"))
    .fetch_one(db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO staff_roles (staff_id, role_key) VALUES ($1, $2)")
        .bind(id)
        .bind(&role)
        .execute(db)
        .await
        .unwrap();
    let mut tx = db.begin().await.unwrap();
    let s = session::create(&mut tx, id, Duration::from_secs(3600))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    s.token
}

struct Res {
    status: StatusCode,
    body: Value,
}

impl Res {
    fn code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap_or("")
    }

    fn field(&self, name: &str) -> &str {
        self.body["error"]["details"]["fields"][name]
            .as_str()
            .unwrap_or("")
    }

    fn id(&self) -> Uuid {
        self.body["id"].as_str().unwrap().parse().unwrap()
    }
}

async fn call(db: &PgPool, method: Method, path: &str, body: Option<Value>, token: &str) -> Res {
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header("x-request-id", "req-fares")
        .header(header::AUTHORIZATION, format!("Bearer {token}"));
    let req = match body {
        Some(b) => req
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string())),
        None => req.body(Body::empty()),
    }
    .unwrap();
    let res = api::router(AppState::new(db.clone(), config()))
        .oneshot(req)
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Res {
        status,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}

async fn get(db: &PgPool, path: &str, token: &str) -> Res {
    call(db, Method::GET, path, None, token).await
}

async fn post(db: &PgPool, path: &str, body: Value, token: &str) -> Res {
    call(db, Method::POST, path, Some(body), token).await
}

async fn patch(db: &PgPool, path: &str, body: Value, token: &str) -> Res {
    call(db, Method::PATCH, path, Some(body), token).await
}

/// The database clock, which stamps versions.
async fn now(db: &PgPool) -> DateTime<Utc> {
    sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(db)
        .await
        .unwrap()
}

/// The places prices are set for: NG-XA served with one city, and a route NG-XA → NG-XB.
struct World {
    /// Holds `fare_rule.edit` and `service_area.edit`.
    admin: String,
    city: Uuid,
    route: Uuid,
}

async fn world(db: &PgPool) -> World {
    boundaries::import_geojson(db, boundaries::Level::State, STATES, "test")
        .await
        .unwrap();
    boundaries::import_geojson(db, boundaries::Level::Lga, LGAS, "test")
        .await
        .unwrap();
    let admin = staff_with(db, &["fare_rule.edit", "service_area.edit"]).await;
    for state in ["NG-XA", "NG-XB"] {
        let res = patch(
            db,
            &format!("/service-areas/states/{state}"),
            json!({"served": true, "reason": "Launch"}),
            &admin,
        )
        .await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    }
    let city = post(
        db,
        "/service-areas/cities",
        json!({"name": "Alpha", "state_code": "NG-XA", "lga_codes": ["TEST-ADM2-A1"], "reason": "Launch"}),
        &admin,
    )
    .await;
    assert_eq!(city.status, StatusCode::CREATED, "{}", city.body);
    let route = post(
        db,
        "/service-areas/routes",
        json!({"from_state": "NG-XA", "to_state": "NG-XB", "reason": "Launch"}),
        &admin,
    )
    .await;
    assert_eq!(route.status, StatusCode::CREATED, "{}", route.body);
    World {
        admin,
        city: city.id(),
        route: route.id(),
    }
}

async fn create_class(db: &PgPool, token: &str, key: &str) -> Res {
    post(
        db,
        "/vehicle-classes",
        json!({"key": key, "name": "Sedan", "seats_min": 4, "reason": "Launching sedans"}),
        token,
    )
    .await
}

fn rule_body(class: Uuid, city: Uuid) -> Value {
    json!({
        "vehicle_class_id": class,
        "city_id": city,
        "base_fare": 50000,
        "per_km": 15000,
        "per_minute": 2000,
        "minimum_fare": 150000,
        "cancellation_fee": 50000,
        "reason": "Launch prices",
    })
}

/// (action, reason) of the audit entries about record `id` of `record_type`, oldest first.
async fn audit_of(db: &PgPool, record_type: &str, id: Uuid) -> Vec<(String, Option<String>)> {
    sqlx::query_as(
        "SELECT action, reason FROM audit_entries WHERE record_type = $1 AND record_id = $2
         ORDER BY created_at, id",
    )
    .bind(record_type)
    .bind(id.to_string())
    .fetch_all(db)
    .await
    .unwrap()
}

#[sqlx::test]
async fn an_admin_creates_a_class_and_a_rule_and_rule_at_returns_it(db: PgPool) {
    let w = world(&db).await;
    let before = now(&db).await;

    let class = create_class(&db, &w.admin, "sedan").await;
    assert_eq!(class.status, StatusCode::CREATED, "{}", class.body);
    assert_eq!(class.body["key"], "sedan");
    assert_eq!(class.body["active"], true);
    let class = class.id();

    let res = post(&db, "/fare-rules", rule_body(class, w.city), &w.admin).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["base_fare"], 50000);
    assert_eq!(res.body["valid_to"], Value::Null);
    let rule = res.id();

    let found = fares::rule_at(&db, class, w.city, now(&db).await)
        .await
        .unwrap()
        .expect("the rule is in force");
    assert_eq!(found.id, rule);
    assert_eq!(found.per_km, 15000);
    // Not yet in force before it was created.
    assert_eq!(
        fares::rule_at(&db, class, w.city, before).await.unwrap(),
        None
    );

    let list = get(&db, &format!("/fare-rules?city_id={}", w.city), &w.admin).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert_eq!(list.body["fare_rules"].as_array().unwrap().len(), 1);
}

#[sqlx::test]
async fn changing_a_rule_creates_a_version_and_the_old_one_stays_for_earlier_times(db: PgPool) {
    let w = world(&db).await;
    let class = create_class(&db, &w.admin, "sedan").await.id();
    let created = post(&db, "/fare-rules", rule_body(class, w.city), &w.admin).await;
    let rule = created.id();
    let old_version = created.body["version_id"].clone();
    let between = now(&db).await;

    let res = patch(
        &db,
        &format!("/fare-rules/{rule}"),
        json!({"per_km": 18000, "reason": "Fuel price rise"}),
        &w.admin,
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["id"], rule.to_string());
    assert_eq!(res.body["per_km"], 18000);
    assert_eq!(res.body["base_fare"], 50000, "amounts not given are kept");
    assert_ne!(res.body["version_id"], old_version);

    let then = fares::rule_at(&db, class, w.city, between)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(then.per_km, 15000);
    assert_eq!(json!(then.version_id), old_version);
    let current = fares::rule_at(&db, class, w.city, now(&db).await)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(current.per_km, 18000);
    // The old version ends exactly when the new one starts.
    assert_eq!(then.valid_to, Some(current.valid_from));

    let history = get(&db, &format!("/fare-rules/{rule}/history"), &w.admin).await;
    assert_eq!(history.status, StatusCode::OK, "{}", history.body);
    let versions = history.body["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0]["per_km"], 18000);
    assert_eq!(versions[0]["valid_to"], Value::Null);
    assert_eq!(versions[1]["per_km"], 15000);

    // Changing nothing creates no version.
    let res = patch(
        &db,
        &format!("/fare-rules/{rule}"),
        json!({"per_km": 18000, "reason": "Same again"}),
        &w.admin,
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let history = get(&db, &format!("/fare-rules/{rule}/history"), &w.admin).await;
    assert_eq!(history.body["versions"].as_array().unwrap().len(), 2);
}

#[sqlx::test]
async fn bad_amounts_classes_cities_and_duplicates_are_refused(db: PgPool) {
    let w = world(&db).await;
    let class = create_class(&db, &w.admin, "sedan").await.id();

    // A negative amount.
    let mut body = rule_body(class, w.city);
    body["minimum_fare"] = json!(-1);
    let res = post(&db, "/fare-rules", body, &w.admin).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.body);
    assert_eq!(res.field("minimum_fare"), "negative");

    // A class that doesn't exist, and one that is deactivated.
    let res = post(
        &db,
        "/fare-rules",
        rule_body(Uuid::new_v4(), w.city),
        &w.admin,
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field("vehicle_class_id"), "unknown");
    let inactive = create_class(&db, &w.admin, "van").await.id();
    let res = patch(
        &db,
        &format!("/vehicle-classes/{inactive}"),
        json!({"active": false, "reason": "Not offered yet"}),
        &w.admin,
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["active"], false);
    let res = post(&db, "/fare-rules", rule_body(inactive, w.city), &w.admin).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field("vehicle_class_id"), "inactive");

    // A city that doesn't exist, and one whose state is no longer served.
    let res = post(
        &db,
        "/fare-rules",
        rule_body(class, Uuid::new_v4()),
        &w.admin,
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field("city_id"), "unknown");
    let res = patch(
        &db,
        "/service-areas/states/NG-XA",
        json!({"served": false, "reason": "Paused"}),
        &w.admin,
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = post(&db, "/fare-rules", rule_body(class, w.city), &w.admin).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field("city_id"), "not_served");
    patch(
        &db,
        "/service-areas/states/NG-XA",
        json!({"served": true, "reason": "Resumed"}),
        &w.admin,
    )
    .await;

    // A second rule for the same class and city.
    let first = post(&db, "/fare-rules", rule_body(class, w.city), &w.admin).await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    let res = post(&db, "/fare-rules", rule_body(class, w.city), &w.admin).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    assert_eq!(res.code(), "fare_rule_exists");
    assert_eq!(
        res.body["error"]["details"]["fare_rule_id"],
        first.id().to_string()
    );

    // A negative change, and a change without a reason.
    let rule = first.id();
    let res = patch(
        &db,
        &format!("/fare-rules/{rule}"),
        json!({"base_fare": -5, "reason": "Typo"}),
        &w.admin,
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field("base_fare"), "negative");
    let res = patch(
        &db,
        &format!("/fare-rules/{rule}"),
        json!({"base_fare": 60000, "reason": " "}),
        &w.admin,
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field("reason"), "required");

    // A duplicate class key.
    let res = create_class(&db, &w.admin, "sedan").await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
}

#[sqlx::test]
async fn changing_prices_needs_fare_rule_edit_and_reading_allows_report_view(db: PgPool) {
    let w = world(&db).await;
    let class = create_class(&db, &w.admin, "sedan").await.id();
    let rule = post(&db, "/fare-rules", rule_body(class, w.city), &w.admin)
        .await
        .id();
    let reporter = staff_with(&db, &["report.view"]).await;
    let nobody = staff_with(&db, &[]).await;

    // report.view reads but cannot change.
    for path in [
        "/vehicle-classes".to_string(),
        "/fare-rules".to_string(),
        format!("/fare-rules/{rule}/history"),
        "/route-prices".to_string(),
    ] {
        assert_eq!(
            get(&db, &path, &reporter).await.status,
            StatusCode::OK,
            "{path}"
        );
        assert_eq!(
            get(&db, &path, &nobody).await.status,
            StatusCode::FORBIDDEN,
            "{path}"
        );
    }
    for token in [&reporter, &nobody] {
        assert_eq!(
            create_class(&db, token, "van").await.status,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            post(&db, "/fare-rules", rule_body(class, w.city), token)
                .await
                .status,
            StatusCode::FORBIDDEN
        );
        let res = patch(
            &db,
            &format!("/fare-rules/{rule}"),
            json!({"per_km": 1, "reason": "No"}),
            token,
        )
        .await;
        assert_eq!(res.status, StatusCode::FORBIDDEN);
        let res = post(
            &db,
            "/route-prices",
            json!({"vehicle_class_id": class, "route_id": w.route, "price": 1, "reason": "No"}),
            token,
        )
        .await;
        assert_eq!(res.status, StatusCode::FORBIDDEN);
    }
    // Nothing changed.
    let history = get(&db, &format!("/fare-rules/{rule}/history"), &w.admin).await;
    assert_eq!(history.body["versions"].as_array().unwrap().len(), 1);
}

#[sqlx::test]
async fn every_change_has_an_audit_entry_with_its_reason(db: PgPool) {
    let w = world(&db).await;
    let class = create_class(&db, &w.admin, "sedan").await.id();
    patch(
        &db,
        &format!("/vehicle-classes/{class}"),
        json!({"name": "Saloon", "reason": "Local name"}),
        &w.admin,
    )
    .await;
    let rule = post(&db, "/fare-rules", rule_body(class, w.city), &w.admin)
        .await
        .id();
    patch(
        &db,
        &format!("/fare-rules/{rule}"),
        json!({"base_fare": 60000, "reason": "New base fare"}),
        &w.admin,
    )
    .await;
    let price = post(
        &db,
        "/route-prices",
        json!({"vehicle_class_id": class, "route_id": w.route, "price": 2500000, "reason": "Route launch"}),
        &w.admin,
    )
    .await;
    assert_eq!(price.status, StatusCode::CREATED, "{}", price.body);
    let price = price.id();
    patch(
        &db,
        &format!("/route-prices/{price}"),
        json!({"price": 2700000, "reason": "Toll increase"}),
        &w.admin,
    )
    .await;

    let some = |a: &str, r: &str| (a.to_string(), Some(r.to_string()));
    assert_eq!(
        audit_of(&db, "vehicle_class", class).await,
        vec![
            some("fare_rule.vehicle_class_create", "Launching sedans"),
            some("fare_rule.vehicle_class_edit", "Local name"),
        ]
    );
    assert_eq!(
        audit_of(&db, "fare_rule", rule).await,
        vec![
            some("fare_rule.create", "Launch prices"),
            some("fare_rule.edit", "New base fare"),
        ]
    );
    assert_eq!(
        audit_of(&db, "route_price", price).await,
        vec![
            some("fare_rule.route_price_create", "Route launch"),
            some("fare_rule.route_price_edit", "Toll increase"),
        ]
    );
}

#[sqlx::test]
async fn route_prices_are_versioned_like_fare_rules(db: PgPool) {
    let w = world(&db).await;
    let class = create_class(&db, &w.admin, "sedan").await.id();
    let body = |price: i64| json!({"vehicle_class_id": class, "route_id": w.route, "price": price, "reason": "Route launch"});

    let res = post(&db, "/route-prices", body(-1), &w.admin).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field("price"), "negative");

    let created = post(&db, "/route-prices", body(2500000), &w.admin).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let id = created.id();
    let res = post(&db, "/route-prices", body(2500000), &w.admin).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);

    let between = now(&db).await;
    let res = patch(
        &db,
        &format!("/route-prices/{id}"),
        json!({"price": 2700000, "reason": "Toll increase"}),
        &w.admin,
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    let then = fares::route_price_at(&db, class, w.route, between)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(then.price, 2500000);
    let current = fares::route_price_at(&db, class, w.route, now(&db).await)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(current.price, 2700000);

    let history = get(&db, &format!("/route-prices/{id}/history"), &w.admin).await;
    assert_eq!(history.status, StatusCode::OK, "{}", history.body);
    assert_eq!(history.body["versions"].as_array().unwrap().len(), 2);
    assert_eq!(
        get(
            &db,
            &format!("/route-prices/{}/history", Uuid::new_v4()),
            &w.admin
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
}
