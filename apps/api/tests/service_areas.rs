//! Admins choose the served states, cities and inter-state routes from imported official
//! boundaries (TASK-007; FT-068; FR-028; TC-010).
//! database: every test runs in its own throwaway database with the migrations applied
//! (#[sqlx::test]); Postgres from docker-compose.yml (DATABASE_URL via .cargo/config.toml).
//! Boundaries come from the small synthetic fixtures in tests/fixtures (never downloaded):
//! states NG-XA (four LGAs, TEST-ADM2-A1..A4) and NG-XB (two, TEST-ADM2-B1..B2).

use std::time::Duration;

use api::{
    auth::session,
    boundaries::{self, ImportError, Level, Release, ReleaseFile},
    config::Config,
    service_areas::{self, ServedCity},
    state::AppState,
};
use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const STATES: &[u8] = include_bytes!("fixtures/boundaries-states.geojson");
const LGAS: &[u8] = include_bytes!("fixtures/boundaries-lgas.geojson");

const A1: &str = "TEST-ADM2-A1";
const A2: &str = "TEST-ADM2-A2";
const A3: &str = "TEST-ADM2-A3";
const A4: &str = "TEST-ADM2-A4";
const B1: &str = "TEST-ADM2-B1";

// Points (longitude, latitude) inside each LGA.
const IN_A1: (f64, f64) = (3.5, 6.5);
const IN_A3: (f64, f64) = (3.5, 7.5);
const IN_A4: (f64, f64) = (4.5, 7.5);
const IN_B1: (f64, f64) = (5.5, 7.0);
const OUTSIDE: (f64, f64) = (10.0, 10.0);

fn config() -> Config {
    Config::from_lookup(|name| match name {
        "API_ENV" => Some("development".into()),
        _ => None,
    })
    .unwrap()
}

async fn import_fixture(db: &PgPool) {
    boundaries::import_geojson(db, Level::State, STATES, "test")
        .await
        .unwrap();
    boundaries::import_geojson(db, Level::Lga, LGAS, "test")
        .await
        .unwrap();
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

async fn admin(db: &PgPool) -> String {
    staff_with(db, &["service_area.edit"]).await
}

struct Res {
    status: StatusCode,
    body: Value,
}

impl Res {
    fn code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap_or("")
    }
}

async fn call(
    db: &PgPool,
    method: Method,
    path: &str,
    body: Option<Value>,
    token: Option<&str>,
) -> Res {
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("x-request-id", "req-areas");
    if let Some(t) = token {
        req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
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
    call(db, Method::GET, path, None, Some(token)).await
}

async fn post(db: &PgPool, path: &str, body: Value, token: &str) -> Res {
    call(db, Method::POST, path, Some(body), Some(token)).await
}

async fn patch(db: &PgPool, path: &str, body: Value, token: &str) -> Res {
    call(db, Method::PATCH, path, Some(body), Some(token)).await
}

async fn serve(db: &PgPool, token: &str, state: &str, served: bool) {
    let res = patch(
        db,
        &format!("/service-areas/states/{state}"),
        json!({"served": served, "reason": "Launch plan"}),
        token,
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["served"], served);
}

async fn create_city(db: &PgPool, token: &str, name: &str, state: &str, lgas: &[&str]) -> Res {
    post(
        db,
        "/service-areas/cities",
        json!({"name": name, "state_code": state, "lga_codes": lgas, "reason": "New city"}),
        token,
    )
    .await
}

fn id_of(res: &Res) -> Uuid {
    res.body["id"].as_str().unwrap().parse().unwrap()
}

async fn city_at(db: &PgPool, (lon, lat): (f64, f64)) -> Option<ServedCity> {
    service_areas::city_at(db, lon, lat).await.unwrap()
}

/// (action, reason) of the audit entries about record `id` of `record_type`, oldest first.
async fn audit_of(db: &PgPool, record_type: &str, id: &str) -> Vec<(String, Option<String>)> {
    sqlx::query_as(
        "SELECT action, reason FROM audit_entries WHERE record_type = $1 AND record_id = $2
         ORDER BY created_at, id",
    )
    .bind(record_type)
    .bind(id)
    .fetch_all(db)
    .await
    .unwrap()
}

type AreaRow = (
    String,
    String,
    String,
    Option<String>,
    String,
    String,
    String,
);

async fn areas(db: &PgPool) -> Vec<AreaRow> {
    sqlx::query_as(
        "SELECT code, name, level, parent_code, ST_AsText(boundary), source, source_version
         FROM admin_areas ORDER BY code",
    )
    .fetch_all(db)
    .await
    .unwrap()
}

// --- Import ---

#[sqlx::test]
async fn importing_twice_gives_the_same_rows(db: PgPool) {
    let s = boundaries::import_geojson(&db, Level::State, STATES, "test")
        .await
        .unwrap();
    let l = boundaries::import_geojson(&db, Level::Lga, LGAS, "test")
        .await
        .unwrap();
    assert_eq!((s.inserted, s.updated, l.inserted, l.updated), (2, 0, 6, 0));
    let first = areas(&db).await;

    let s = boundaries::import_geojson(&db, Level::State, STATES, "test")
        .await
        .unwrap();
    let l = boundaries::import_geojson(&db, Level::Lga, LGAS, "test")
        .await
        .unwrap();
    assert_eq!((s.inserted, s.updated, l.inserted, l.updated), (0, 2, 0, 6));
    assert_eq!(areas(&db).await, first);

    assert_eq!(first.len(), 8);
    let parent = |code: &str| first.iter().find(|r| r.0 == code).unwrap().3.clone();
    assert_eq!(parent("NG-XA"), None);
    assert_eq!(parent(A1).as_deref(), Some("NG-XA"));
    assert_eq!(parent(A4).as_deref(), Some("NG-XA"));
    // B1 touches NG-XA along its western edge but lies in NG-XB.
    assert_eq!(parent(B1).as_deref(), Some("NG-XB"));
    assert_eq!(parent("TEST-ADM2-B2").as_deref(), Some("NG-XB"));
    assert!(
        first
            .iter()
            .all(|r| r.4.starts_with("MULTIPOLYGON") && r.5 == "geoBoundaries")
    );
}

#[sqlx::test]
async fn lgas_without_their_states_import_nothing(db: PgPool) {
    let err = boundaries::import_geojson(&db, Level::Lga, LGAS, "test")
        .await
        .unwrap_err();
    assert!(matches!(err, ImportError::NoParentState { .. }), "{err}");
    assert!(areas(&db).await.is_empty());
}

#[sqlx::test]
async fn a_code_imported_at_another_level_is_refused(db: PgPool) {
    boundaries::import_geojson(&db, Level::State, STATES, "test")
        .await
        .unwrap();
    let err = boundaries::import_geojson(&db, Level::Lga, STATES, "test")
        .await
        .unwrap_err();
    assert!(matches!(err, ImportError::LevelConflict { .. }), "{err}");
}

fn release(states_sha: String, lgas_sha: String) -> Release {
    let files: &'static [ReleaseFile] = Box::leak(Box::new([
        ReleaseFile {
            level: Level::State,
            url: "https://boundaries.test/adm1.geojson",
            sha256: Box::leak(states_sha.into_boxed_str()),
        },
        ReleaseFile {
            level: Level::Lga,
            url: "https://boundaries.test/adm2.geojson",
            sha256: Box::leak(lgas_sha.into_boxed_str()),
        },
    ]));
    Release {
        version: "test release",
        files,
    }
}

fn fake_fetch(url: &str) -> Result<Vec<u8>, String> {
    match url {
        "https://boundaries.test/adm1.geojson" => Ok(STATES.to_vec()),
        "https://boundaries.test/adm2.geojson" => Ok(LGAS.to_vec()),
        _ => Err("not found".into()),
    }
}

#[sqlx::test]
async fn a_download_whose_checksum_does_not_match_is_refused(db: PgPool) {
    // The states match; the LGAs don't. Nothing is imported, not even the states.
    let bad = release(
        boundaries::sha256_hex(STATES),
        boundaries::sha256_hex(b"other"),
    );
    let err = boundaries::download_and_import(&db, &bad, fake_fetch)
        .await
        .unwrap_err();
    match &err {
        ImportError::Checksum { url, actual, .. } => {
            assert_eq!(url, "https://boundaries.test/adm2.geojson");
            assert_eq!(actual, &boundaries::sha256_hex(LGAS));
        }
        other => panic!("expected a checksum error, got {other}"),
    }
    assert!(areas(&db).await.is_empty());

    let good = release(boundaries::sha256_hex(STATES), boundaries::sha256_hex(LGAS));
    let reports = boundaries::download_and_import(&db, &good, fake_fetch)
        .await
        .unwrap();
    assert_eq!(reports.len(), 2);
    let rows = areas(&db).await;
    assert_eq!(rows.len(), 8);
    assert!(rows.iter().all(|r| r.6 == "test release"));
}

#[test]
fn the_pinned_release_fetches_states_then_lgas_over_https() {
    let files = boundaries::RELEASE.files;
    assert_eq!(
        files.iter().map(|f| f.level).collect::<Vec<_>>(),
        [Level::State, Level::Lga]
    );
    assert!(files.iter().all(|f| f.url.starts_with("https://")));
}

// --- Admin areas ---

#[sqlx::test]
async fn admin_areas_are_listed_by_level_and_state(db: PgPool) {
    import_fixture(&db).await;
    let token = staff_with(&db, &["fare_rule.edit"]).await;

    let res = get(&db, "/admin-areas?level=state", &token).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(
        res.body["areas"],
        json!([
            {"code": "NG-XA", "name": "Testa", "level": "state", "parent_code": null, "served": false},
            {"code": "NG-XB", "name": "Testb", "level": "state", "parent_code": null, "served": false},
        ])
    );

    let res = get(&db, "/admin-areas?state=NG-XB&geometry=true", &token).await;
    let lgas = res.body["areas"].as_array().unwrap();
    assert_eq!(lgas.len(), 2);
    assert_eq!(lgas[0]["code"], "TEST-ADM2-B2"); // "Testb East" before "Testb West"
    assert_eq!(lgas[0]["served"], Value::Null);
    assert_eq!(lgas[0]["geometry"]["type"], "MultiPolygon");

    let res = get(&db, "/admin-areas", &token).await;
    assert_eq!(res.body["areas"].as_array().unwrap().len(), 8);

    let res = get(&db, "/admin-areas?level=ward", &token).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
}

// --- Served states and cities ---

#[sqlx::test]
async fn a_city_in_a_served_state_is_found_by_point(db: PgPool) {
    import_fixture(&db).await;
    let token = admin(&db).await;

    // Created before its state is served: not served yet.
    let res = create_city(&db, &token, "Testa City", "NG-XA", &[A1, A2, A3]).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let id = id_of(&res);
    assert_eq!(res.body["lga_codes"], json!([A1, A2, A3]));
    assert_eq!(res.body["served"], false);
    assert_eq!(city_at(&db, IN_A1).await, None);

    serve(&db, &token, "NG-XA", true).await;
    let expected = ServedCity {
        id,
        name: "Testa City".into(),
        state_code: "NG-XA".into(),
    };
    assert_eq!(city_at(&db, IN_A1).await, Some(expected.clone()));
    assert_eq!(city_at(&db, IN_A3).await, Some(expected));
    // Outside its LGAs, in an unserved state, and outside every state.
    assert_eq!(city_at(&db, IN_A4).await, None);
    assert_eq!(city_at(&db, OUTSIDE).await, None);
    let res = create_city(&db, &token, "Testb City", "NG-XB", &[B1]).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(city_at(&db, IN_B1).await, None);

    // The city's boundary is the union of its LGAs.
    let res = get(
        &db,
        "/service-areas/cities?state=NG-XA&geometry=true",
        &token,
    )
    .await;
    let city = &res.body["cities"][0];
    assert_eq!(city["served"], true);
    assert_eq!(city["boundary"]["type"], "MultiPolygon");
    let area: f64 =
        sqlx::query_scalar("SELECT ST_Area(boundary) FROM service_cities WHERE id = $1")
            .bind(id)
            .fetch_one(&db)
            .await
            .unwrap();
    assert!((area - 3.0).abs() < 1e-9, "{area}");

    // Unserving the state, then deactivating the city.
    serve(&db, &token, "NG-XA", false).await;
    assert_eq!(city_at(&db, IN_A1).await, None);
    serve(&db, &token, "NG-XA", true).await;
    let res = patch(
        &db,
        &format!("/service-areas/cities/{id}"),
        json!({"active": false, "reason": "Paused"}),
        &token,
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["active"], false);
    assert_eq!(city_at(&db, IN_A1).await, None);

    let audit = audit_of(&db, "service_city", &id.to_string()).await;
    assert_eq!(
        audit,
        [
            ("service_area.city_create".into(), Some("New city".into())),
            ("service_area.city_edit".into(), Some("Paused".into())),
        ]
    );
    let audit = audit_of(&db, "service_state", "NG-XA").await;
    assert_eq!(audit.len(), 3);
    assert!(
        audit
            .iter()
            .all(|(a, r)| a == "service_area.state_edit" && r.as_deref() == Some("Launch plan"))
    );
}

#[sqlx::test]
async fn serving_a_state_twice_or_an_unknown_one(db: PgPool) {
    import_fixture(&db).await;
    let token = admin(&db).await;
    serve(&db, &token, "NG-XA", true).await;
    serve(&db, &token, "NG-XA", true).await;
    assert_eq!(audit_of(&db, "service_state", "NG-XA").await.len(), 1);

    let body = json!({"served": true, "reason": "x"});
    let res = patch(&db, "/service-areas/states/NG-ZZ", body.clone(), &token).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    let res = patch(&db, &format!("/service-areas/states/{A1}"), body, &token).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "an LGA is not a state");
    let res = patch(
        &db,
        "/service-areas/states/NG-XB",
        json!({"served": true, "reason": "  "}),
        &token,
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test]
async fn lgas_must_be_in_the_state_and_in_no_other_active_city(db: PgPool) {
    import_fixture(&db).await;
    let token = admin(&db).await;
    let first = create_city(&db, &token, "First", "NG-XA", &[A1, A2]).await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    let first_id = id_of(&first);

    // An LGA of another state.
    let res = create_city(&db, &token, "Mixed", "NG-XA", &[A3, B1]).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.body);
    assert_eq!(res.body["error"]["details"]["lga_codes"], json!([B1]));
    // Unknown codes, and no LGAs at all.
    let res = create_city(&db, &token, "Unknown", "NG-XA", &["NOPE"]).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = create_city(&db, &token, "Empty", "NG-XA", &[]).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = create_city(&db, &token, "Nowhere", "NG-ZZ", &[A3]).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    // An LGA already in an active city.
    let res = create_city(&db, &token, "Second", "NG-XA", &[A2, A3]).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    assert_eq!(res.code(), "lga_in_other_city");
    assert_eq!(
        res.body["error"]["details"]["lgas"],
        json!([{"lga_code": A2, "city_id": first_id, "city_name": "First"}])
    );
    // Or moved into one by an edit.
    let second = create_city(&db, &token, "Second", "NG-XA", &[A3]).await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.body);
    let second_id = id_of(&second);
    let res = patch(
        &db,
        &format!("/service-areas/cities/{second_id}"),
        json!({"lga_codes": [A1, A3], "reason": "Grow"}),
        &token,
    )
    .await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    // The same name as an active city of the state.
    let res = create_city(&db, &token, "first", "NG-XA", &[A4]).await;
    assert_eq!(res.code(), "city_name_taken");

    // Deactivating a city frees its LGAs; reactivating it then conflicts.
    let res = patch(
        &db,
        &format!("/service-areas/cities/{first_id}"),
        json!({"active": false, "reason": "Merge"}),
        &token,
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let res = patch(
        &db,
        &format!("/service-areas/cities/{second_id}"),
        json!({"name": "Merged", "lga_codes": [A1, A2, A3], "reason": "Merge"}),
        &token,
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["name"], "Merged");
    assert_eq!(res.body["lga_codes"], json!([A1, A2, A3]));
    let res = patch(
        &db,
        &format!("/service-areas/cities/{first_id}"),
        json!({"active": true, "reason": "Undo"}),
        &token,
    )
    .await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);

    // The merged city's boundary follows its LGAs.
    serve(&db, &token, "NG-XA", true).await;
    assert_eq!(city_at(&db, IN_A1).await.map(|c| c.id), Some(second_id));

    // Changing nothing writes no audit entry; nothing is deleted.
    let before = audit_of(&db, "service_city", &second_id.to_string())
        .await
        .len();
    let res = patch(
        &db,
        &format!("/service-areas/cities/{second_id}"),
        json!({"name": "Merged", "reason": "Again"}),
        &token,
    )
    .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(
        audit_of(&db, "service_city", &second_id.to_string())
            .await
            .len(),
        before
    );
    let res = get(&db, "/service-areas/cities", &token).await;
    assert_eq!(res.body["cities"].as_array().unwrap().len(), 2);

    let res = patch(
        &db,
        &format!("/service-areas/cities/{}", Uuid::new_v4()),
        json!({"active": false, "reason": "x"}),
        &token,
    )
    .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
}

// --- Routes ---

#[sqlx::test]
async fn routes_are_per_ordered_pair_and_can_be_deactivated(db: PgPool) {
    import_fixture(&db).await;
    let token = admin(&db).await;
    let body =
        |from: &str, to: &str| json!({"from_state": from, "to_state": to, "reason": "Demand"});

    // Both states must be served.
    serve(&db, &token, "NG-XA", true).await;
    let res = post(&db, "/service-areas/routes", body("NG-XA", "NG-XB"), &token).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.body);
    assert_eq!(
        res.body["error"]["details"]["fields"]["to_state"],
        "not_served"
    );
    serve(&db, &token, "NG-XB", true).await;

    let res = post(&db, "/service-areas/routes", body("NG-XA", "NG-XB"), &token).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["offered"], true);
    let there = id_of(&res);
    let res = post(&db, "/service-areas/routes", body("NG-XA", "NG-XB"), &token).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), "route_exists");
    assert_eq!(res.body["error"]["details"]["route_id"], there.to_string());

    // The reverse is a separate route.
    assert_eq!(
        service_areas::route(&db, "NG-XB", "NG-XA").await.unwrap(),
        None
    );
    let res = post(&db, "/service-areas/routes", body("NG-XB", "NG-XA"), &token).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let back = id_of(&res);
    assert_ne!(there, back);
    let found = |from: &'static str, to: &'static str| {
        let db = db.clone();
        async move {
            service_areas::route(&db, from, to)
                .await
                .unwrap()
                .map(|r| r.id)
        }
    };
    assert_eq!(found("NG-XA", "NG-XB").await, Some(there));
    assert_eq!(found("NG-XB", "NG-XA").await, Some(back));

    // Deactivating one direction leaves the other.
    let res = patch(
        &db,
        &format!("/service-areas/routes/{there}"),
        json!({"active": false, "reason": "Road closed"}),
        &token,
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["offered"], false);
    assert_eq!(found("NG-XA", "NG-XB").await, None);
    assert_eq!(found("NG-XB", "NG-XA").await, Some(back));

    // A route is not offered while a state is unserved, and can't be reactivated then.
    serve(&db, &token, "NG-XB", false).await;
    assert_eq!(found("NG-XB", "NG-XA").await, None);
    let res = patch(
        &db,
        &format!("/service-areas/routes/{there}"),
        json!({"active": true, "reason": "Reopened"}),
        &token,
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Identical and unknown states.
    let res = post(&db, "/service-areas/routes", body("NG-XA", "NG-XA"), &token).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = post(&db, "/service-areas/routes", body("NG-XA", "NG-ZZ"), &token).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    let res = get(&db, "/service-areas/routes", &token).await;
    assert_eq!(res.body["routes"].as_array().unwrap().len(), 2);
    assert_eq!(
        audit_of(&db, "service_route", &there.to_string()).await,
        [
            ("service_area.route_create".into(), Some("Demand".into())),
            ("service_area.route_edit".into(), Some("Road closed".into())),
        ]
    );
}

// --- Permissions ---

#[sqlx::test]
async fn reading_needs_service_area_or_fare_rule_edit_and_writing_service_area_edit(db: PgPool) {
    import_fixture(&db).await;
    let pricer = staff_with(&db, &["fare_rule.edit"]).await;
    let nobody = staff_with(&db, &["driver.view"]).await;
    let reads = [
        "/admin-areas",
        "/service-areas/cities",
        "/service-areas/routes",
    ];
    let writes = [
        (
            Method::PATCH,
            "/service-areas/states/NG-XA".to_string(),
            json!({"served": true, "reason": "x"}),
        ),
        (
            Method::POST,
            "/service-areas/cities".to_string(),
            json!({"name": "C", "state_code": "NG-XA", "lga_codes": [A1], "reason": "x"}),
        ),
        (
            Method::PATCH,
            format!("/service-areas/cities/{}", Uuid::new_v4()),
            json!({"active": false, "reason": "x"}),
        ),
        (
            Method::POST,
            "/service-areas/routes".to_string(),
            json!({"from_state": "NG-XA", "to_state": "NG-XB", "reason": "x"}),
        ),
        (
            Method::PATCH,
            format!("/service-areas/routes/{}", Uuid::new_v4()),
            json!({"active": false, "reason": "x"}),
        ),
    ];

    for path in reads {
        assert_eq!(
            get(&db, path, &pricer).await.status,
            StatusCode::OK,
            "{path}"
        );
        assert_eq!(
            get(&db, path, &nobody).await.status,
            StatusCode::FORBIDDEN,
            "{path}"
        );
        let res = call(&db, Method::GET, path, None, None).await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{path}");
    }
    for (method, path, body) in writes {
        for token in [&pricer, &nobody] {
            let res = call(&db, method.clone(), &path, Some(body.clone()), Some(token)).await;
            assert_eq!(res.status, StatusCode::FORBIDDEN, "{method} {path}");
            assert_eq!(res.code(), "forbidden");
        }
    }
    let changed: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM service_states) + (SELECT count(*) FROM service_cities)
              + (SELECT count(*) FROM service_routes)",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(changed, 0);
}

#[sqlx::test]
async fn every_change_has_an_audit_entry_with_its_reason(db: PgPool) {
    import_fixture(&db).await;
    let token = admin(&db).await;
    serve(&db, &token, "NG-XA", true).await;
    serve(&db, &token, "NG-XB", true).await;
    let city = create_city(&db, &token, "C", "NG-XA", &[A1]).await;
    patch(
        &db,
        &format!("/service-areas/cities/{}", id_of(&city)),
        json!({"name": "D", "reason": "Rename"}),
        &token,
    )
    .await;
    let route = post(
        &db,
        "/service-areas/routes",
        json!({"from_state": "NG-XA", "to_state": "NG-XB", "reason": "Open"}),
        &token,
    )
    .await;
    patch(
        &db,
        &format!("/service-areas/routes/{}", id_of(&route)),
        json!({"active": false, "reason": "Close"}),
        &token,
    )
    .await;

    // A change without a reason is refused and leaves no trace.
    let res = create_city(&db, &token, "E", "NG-XA", &[A2]).await;
    assert_eq!(res.status, StatusCode::CREATED);
    let res = post(
        &db,
        "/service-areas/cities",
        json!({"name": "F", "state_code": "NG-XA", "lga_codes": [A3], "reason": ""}),
        &token,
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    type Entry = (
        String,
        Option<String>,
        Option<Uuid>,
        Option<String>,
        Option<Value>,
    );
    let entries: Vec<Entry> = sqlx::query_as(
        "SELECT action, reason, staff_id, request_id, after FROM audit_entries
             WHERE record_type LIKE 'service_%' ORDER BY created_at, id",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    let actions: Vec<&str> = entries.iter().map(|e| e.0.as_str()).collect();
    assert_eq!(
        actions,
        [
            "service_area.state_edit",
            "service_area.state_edit",
            "service_area.city_create",
            "service_area.city_edit",
            "service_area.route_create",
            "service_area.route_edit",
            "service_area.city_create",
        ]
    );
    for (action, reason, staff_id, request_id, after) in &entries {
        assert!(reason.as_deref().is_some_and(|r| !r.is_empty()), "{action}");
        assert!(staff_id.is_some(), "{action}");
        assert_eq!(request_id.as_deref(), Some("req-areas"), "{action}");
        assert!(after.is_some(), "{action}");
    }

    // Imports are recorded as system changes.
    let imports: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_entries WHERE action = 'admin_areas.import' AND staff_id IS NULL",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(imports, 2);
}

#[sqlx::test]
async fn reimporting_lgas_keeps_city_boundaries_current(db: PgPool) {
    import_fixture(&db).await;
    let token = admin(&db).await;
    serve(&db, &token, "NG-XA", true).await;
    let city = create_city(&db, &token, "C", "NG-XA", &[A1]).await;
    assert_eq!(city.status, StatusCode::CREATED);
    // Simulate an older import with a smaller A1, then re-import the fixture.
    sqlx::query(
        "UPDATE admin_areas SET boundary = ST_Multi(ST_MakeEnvelope(3, 6, 3.2, 6.2, 4326)) WHERE code = $1",
    )
    .bind(A1)
    .execute(&db)
    .await
    .unwrap();
    let mut tx = db.begin().await.unwrap();
    sqlx::query(
        "UPDATE service_cities SET boundary = ST_Multi(ST_MakeEnvelope(3, 6, 3.2, 6.2, 4326))",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(city_at(&db, IN_A1).await, None);

    boundaries::import_geojson(&db, Level::Lga, LGAS, "test")
        .await
        .unwrap();
    assert_eq!(city_at(&db, IN_A1).await.map(|c| c.id), Some(id_of(&city)));
}
