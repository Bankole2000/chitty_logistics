//! Admins search the audit log by staff member, record and date (TASK-009; FT-067, FR-023;
//! TC-010).
//! database: every test runs in its own throwaway database with the migrations applied
//! (#[sqlx::test]); Postgres from docker-compose.yml (DATABASE_URL via .cargo/config.toml).

use std::{collections::BTreeSet, time::Duration};

use api::{auth::session, config::Config, state::AppState};
use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use chrono::{DateTime, TimeZone, Utc};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

fn config(page_max: Option<&str>) -> Config {
    let page_max = page_max.map(str::to_string);
    Config::from_lookup(move |name| match name {
        "API_ENV" => Some("development".into()),
        "AUDIT_PAGE_MAX" => page_max.clone(),
        _ => None,
    })
    .unwrap()
}

/// An active staff member with `role`, signed in (a session made directly, as sign-in would).
struct Person {
    id: Uuid,
    token: String,
}

async fn person(db: &PgPool, email: &str, name: &str, role: &str) -> Person {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO staff (email, name, status) VALUES ($1, $2, 'active') RETURNING id",
    )
    .bind(email)
    .bind(name)
    .fetch_one(db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO staff_roles (staff_id, role_key) VALUES ($1, $2)")
        .bind(id)
        .bind(role)
        .execute(db)
        .await
        .unwrap();
    let mut tx = db.begin().await.unwrap();
    let s = session::create(&mut tx, id, Duration::from_secs(3600))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    Person { id, token: s.token }
}

fn at(day: u32, hour: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, day, hour, 0, 0).unwrap()
}

/// Writes an entry directly (the log only allows inserts), returning its id.
async fn entry(
    db: &PgPool,
    actor: Option<Uuid>,
    action: &str,
    record: (&str, &str),
    created_at: DateTime<Utc>,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO audit_entries
             (staff_id, action, record_type, record_id, before, after, reason, request_id, created_at)
         VALUES ($1, $2, $3, $4, '{\"status\": \"active\"}', '{\"status\": \"archived\"}',
                 'Left the company', 'req-1', $5)
         RETURNING id",
    )
    .bind(actor)
    .bind(action)
    .bind(record.0)
    .bind(record.1)
    .bind(created_at)
    .fetch_one(db)
    .await
    .unwrap()
}

async fn get_with(db: &PgPool, cfg: Config, path: &str, bearer: &str) -> (StatusCode, Value) {
    let req = Request::get(path)
        .header("x-request-id", "req-audit")
        .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
        .body(Body::empty())
        .unwrap();
    let res = api::router(AppState::new(db.clone(), cfg))
        .oneshot(req)
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn get(db: &PgPool, path: &str, bearer: &str) -> (StatusCode, Value) {
    get_with(db, config(None), path, bearer).await
}

/// The ids of a 200 page, in order.
fn ids(body: &Value) -> Vec<Uuid> {
    body["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().parse().unwrap())
        .collect()
}

/// A small log: two staff members changing staff and driver records over three days, plus
/// one system entry. Returns (admin, ops, entry ids oldest first).
async fn seed(db: &PgPool) -> (Person, Person, Vec<Uuid>) {
    let admin = person(db, "admin@example.test", "Ada Admin", "admin").await;
    let ops = person(db, "ops@example.test", "Obi Ops", "operations").await;
    let target = ops.id.to_string();
    let e = vec![
        entry(
            db,
            Some(admin.id),
            "staff.create",
            ("staff", &target),
            at(1, 9),
        )
        .await,
        entry(
            db,
            Some(ops.id),
            "driver.approve",
            ("driver", "d-1"),
            at(1, 12),
        )
        .await,
        entry(
            db,
            Some(admin.id),
            "staff.edit_role",
            ("staff", &target),
            at(2, 9),
        )
        .await,
        entry(
            db,
            None,
            "driver.expire_documents",
            ("driver", "d-1"),
            at(2, 23),
        )
        .await,
        entry(
            db,
            Some(ops.id),
            "driver.suspend",
            ("driver", "d-2"),
            at(3, 8),
        )
        .await,
        entry(
            db,
            Some(admin.id),
            "staff.archive",
            ("staff", "other"),
            at(3, 10),
        )
        .await,
    ];
    (admin, ops, e)
}

/// `ids` newest first.
fn newest_first(ids: &[Uuid]) -> Vec<Uuid> {
    ids.iter().rev().copied().collect()
}

#[sqlx::test]
async fn without_filters_every_entry_is_returned_newest_first_with_its_details(db: PgPool) {
    let (admin, _, e) = seed(&db).await;
    let (status, body) = get(&db, "/audit-entries", &admin.token).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&body), newest_first(&e));
    assert_eq!(body["next_cursor"], Value::Null);

    let newest = &body["entries"][0];
    assert_eq!(
        newest,
        &json!({
            "id": e[5].to_string(),
            "actor": {"id": admin.id.to_string(), "name": "Ada Admin", "email": "admin@example.test"},
            "action": "staff.archive",
            "record": {"type": "staff", "id": "other"},
            "reason": "Left the company",
            "request_id": "req-1",
            "created_at": "2026-11-03T10:00:00Z",
            "before": {"status": "active"},
            "after": {"status": "archived"},
        })
    );
    // The system entry has no actor.
    assert_eq!(body["entries"][2]["actor"], Value::Null);
}

#[sqlx::test]
async fn filtering_by_actor_returns_only_their_entries(db: PgPool) {
    let (admin, ops, e) = seed(&db).await;
    let (status, body) = get(
        &db,
        &format!("/audit-entries?actor_id={}", ops.id),
        &admin.token,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&body), vec![e[4], e[1]]);

    let (_, body) = get(
        &db,
        &format!("/audit-entries?actor_id={}", admin.id),
        &admin.token,
    )
    .await;
    assert_eq!(ids(&body), vec![e[5], e[2], e[0]]);

    let (_, body) = get(
        &db,
        &format!("/audit-entries?actor_id={}", Uuid::new_v4()),
        &admin.token,
    )
    .await;
    assert_eq!(ids(&body), Vec::<Uuid>::new());
}

#[sqlx::test]
async fn filtering_by_record_returns_only_that_records_entries(db: PgPool) {
    let (admin, ops, e) = seed(&db).await;
    let (status, body) = get(
        &db,
        &format!("/audit-entries?record_type=staff&record_id={}", ops.id),
        &admin.token,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&body), vec![e[2], e[0]]);

    let (_, body) = get(
        &db,
        "/audit-entries?record_type=driver&record_id=d-1",
        &admin.token,
    )
    .await;
    assert_eq!(ids(&body), vec![e[3], e[1]]);

    // A record type alone: every record of that kind.
    let (_, body) = get(&db, "/audit-entries?record_type=driver", &admin.token).await;
    assert_eq!(ids(&body), vec![e[4], e[3], e[1]]);
}

#[sqlx::test]
async fn filtering_by_date_range_is_inclusive_at_both_ends(db: PgPool) {
    let (admin, _, e) = seed(&db).await;
    let (status, body) = get(
        &db,
        "/audit-entries?from=2026-11-01T12:00:00Z&to=2026-11-02T23:00:00Z",
        &admin.token,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&body), vec![e[3], e[2], e[1]]);

    // Offsets are honoured: 09:00 in Lagos (UTC+1) is 08:00 UTC, so the 08:00 UTC entry is
    // included; reading the time as UTC would leave it out.
    let (_, body) = get(
        &db,
        "/audit-entries?from=2026-11-03T09:00:00%2B01:00",
        &admin.token,
    )
    .await;
    assert_eq!(ids(&body), vec![e[5], e[4]]);

    let (_, body) = get(&db, "/audit-entries?to=2026-11-01T09:00:00Z", &admin.token).await;
    assert_eq!(ids(&body), vec![e[0]]);
}

#[sqlx::test]
async fn filters_combine(db: PgPool) {
    let (admin, ops, e) = seed(&db).await;
    let (status, body) = get(
        &db,
        &format!(
            "/audit-entries?actor_id={}&record_type=driver&from=2026-11-02T00:00:00Z",
            ops.id
        ),
        &admin.token,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&body), vec![e[4]]);

    let (_, body) = get(
        &db,
        &format!(
            "/audit-entries?actor_id={}&record_type=staff&record_id={}&to=2026-11-01T23:59:59Z",
            admin.id, ops.id
        ),
        &admin.token,
    )
    .await;
    assert_eq!(ids(&body), vec![e[0]]);
}

#[sqlx::test]
async fn pages_return_every_entry_once_even_with_equal_times(db: PgPool) {
    let admin = person(&db, "admin@example.test", "Ada Admin", "admin").await;
    // 23 entries, several sharing a time (as entries of one transaction do).
    let mut all = Vec::new();
    for i in 0..23u32 {
        all.push(
            entry(
                &db,
                Some(admin.id),
                "staff.edit_role",
                ("staff", &format!("s-{i}")),
                at(1 + i / 4, 9),
            )
            .await,
        );
    }
    // Newest first: by time, then id descending.
    let mut expected: Vec<(DateTime<Utc>, Uuid)> = Vec::new();
    for (i, id) in all.iter().enumerate() {
        expected.push((at(1 + i as u32 / 4, 9), *id));
    }
    expected.sort_by(|a, b| b.cmp(a));
    let expected: Vec<Uuid> = expected.into_iter().map(|(_, id)| id).collect();

    let mut seen = Vec::new();
    let mut cursor: Option<String> = None;
    let mut pages = 0;
    loop {
        let path = match &cursor {
            Some(c) => format!("/audit-entries?limit=5&cursor={c}"),
            None => "/audit-entries?limit=5".to_string(),
        };
        let (status, body) = get(&db, &path, &admin.token).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let page = ids(&body);
        assert!(page.len() <= 5);
        seen.extend(page);
        pages += 1;
        match body["next_cursor"].as_str() {
            Some(c) => cursor = Some(c.to_string()),
            None => break,
        }
    }
    assert_eq!(pages, 5);
    assert_eq!(seen, expected);
    assert_eq!(seen.iter().collect::<BTreeSet<_>>().len(), 23);

    // A page that ends exactly at the last entry has no next cursor.
    let (_, body) = get(&db, "/audit-entries?limit=23", &admin.token).await;
    assert_eq!(ids(&body).len(), 23);
    assert_eq!(body["next_cursor"], Value::Null);
}

#[sqlx::test]
async fn pagination_works_with_filters_and_the_default_limit_is_50(db: PgPool) {
    let admin = person(&db, "admin@example.test", "Ada Admin", "admin").await;
    for i in 0..60u32 {
        let kind = if i % 2 == 0 { "staff" } else { "driver" };
        entry(
            &db,
            Some(admin.id),
            "x.y",
            (kind, &i.to_string()),
            at(1, 0) + chrono::Duration::minutes(i.into()),
        )
        .await;
    }
    let (_, body) = get(&db, "/audit-entries", &admin.token).await;
    assert_eq!(ids(&body).len(), 50);
    let cursor = body["next_cursor"].as_str().unwrap().to_string();
    let (_, body) = get(
        &db,
        &format!("/audit-entries?cursor={cursor}"),
        &admin.token,
    )
    .await;
    assert_eq!(ids(&body).len(), 10);
    assert_eq!(body["next_cursor"], Value::Null);

    let (_, first) = get(
        &db,
        "/audit-entries?record_type=driver&limit=20",
        &admin.token,
    )
    .await;
    assert_eq!(ids(&first).len(), 20);
    let cursor = first["next_cursor"].as_str().unwrap().to_string();
    let (_, second) = get(
        &db,
        &format!("/audit-entries?record_type=driver&limit=20&cursor={cursor}"),
        &admin.token,
    )
    .await;
    assert_eq!(ids(&second).len(), 10);
    for e in first["entries"]
        .as_array()
        .unwrap()
        .iter()
        .chain(second["entries"].as_array().unwrap())
    {
        assert_eq!(e["record"]["type"], "driver");
    }
}

#[sqlx::test]
async fn limit_above_the_configured_page_max_is_refused(db: PgPool) {
    let admin = person(&db, "admin@example.test", "Ada Admin", "admin").await;
    let (status, body) = get(&db, "/audit-entries?limit=201", &admin.token).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["details"]["fields"]["limit"], "range");

    let (status, _) = get_with(
        &db,
        config(Some("10")),
        "/audit-entries?limit=11",
        &admin.token,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = get_with(
        &db,
        config(Some("10")),
        "/audit-entries?limit=10",
        &admin.token,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test]
async fn without_audit_view_the_answer_is_403_and_reveals_nothing(db: PgPool) {
    let (_, ops, _) = seed(&db).await;
    // Operations does not hold audit.view in the drafted roles, even with a bad query.
    for path in ["/audit-entries", "/audit-entries?from=yesterday"] {
        let (status, body) = get(&db, path, &ops.token).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}: {body}");
        assert_eq!(body["error"]["code"], "forbidden");
        assert!(body.get("entries").is_none());
    }
}

#[sqlx::test]
async fn without_a_session_the_answer_is_401(db: PgPool) {
    let (status, body) = get(&db, "/audit-entries", "not-a-token").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "unauthenticated");
}

#[sqlx::test]
async fn invalid_dates_and_other_bad_parameters_are_422(db: PgPool) {
    let admin = person(&db, "admin@example.test", "Ada Admin", "admin").await;
    let cases = [
        ("from=yesterday", "from", "format"),
        ("to=2026-11-31T00:00:00Z", "to", "format"),
        ("from=2026-11-01", "from", "format"),
        (
            "from=2026-11-02T00:00:00Z&to=2026-11-01T00:00:00Z",
            "to",
            "before_from",
        ),
        ("actor_id=nobody", "actor_id", "format"),
        ("record_id=d-1", "record_type", "required"),
        ("cursor=garbage", "cursor", "format"),
        ("limit=0", "limit", "range"),
    ];
    for (query, field, problem) in cases {
        let (status, body) = get(&db, &format!("/audit-entries?{query}"), &admin.token).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{query}: {body}");
        assert_eq!(body["error"]["code"], "invalid_request", "{query}");
        assert_eq!(
            body["error"]["details"]["fields"][field], problem,
            "{query}: {body}"
        );
        assert_eq!(body["error"]["request_id"], "req-audit");
    }
}

#[sqlx::test]
async fn searching_does_not_change_the_log(db: PgPool) {
    let (admin, _, e) = seed(&db).await;
    get(&db, "/audit-entries", &admin.token).await;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_entries")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(count, e.len() as i64);
}
