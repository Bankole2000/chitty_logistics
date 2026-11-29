//! Driver sign-in with a phone number and an SMS code, sessions, sign-out, rate limits and
//! the separation of driver and staff sessions (TASK-010; FT-029; FR-015; TC-004).
//! database: every test runs in its own throwaway database with the migrations applied
//! (#[sqlx::test]); Postgres from docker-compose.yml (DATABASE_URL via .cargo/config.toml).

use std::sync::{Arc, Mutex};

use api::{
    auth::{admin, secrets},
    config::Config,
    driver::sms::{SendFuture, SignInCodeMessage, SmsSender, UnavailableSender},
    state::AppState,
};
use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const IP: &str = "203.0.113.7";
const PHONE: &str = "0803 123 4567";
const E164: &str = "+2348031234567";

fn config() -> Config {
    Config::from_lookup(|name| match name {
        "API_CLIENT_IP_HEADER" => Some("x-test-client-ip".into()),
        "API_ENV" => Some("development".into()),
        _ => None,
    })
    .unwrap()
}

/// Collects the codes "sent", so tests can sign in with them.
#[derive(Default)]
struct Outbox(Mutex<Vec<(String, String)>>);

impl SmsSender for Outbox {
    fn send<'a>(&'a self, m: &'a SignInCodeMessage) -> SendFuture<'a> {
        self.0
            .lock()
            .unwrap()
            .push((m.phone.clone(), m.code.clone()));
        Box::pin(async { Ok(()) })
    }
}

struct Ctx {
    db: PgPool,
    outbox: Arc<Outbox>,
    sms: Arc<dyn SmsSender>,
}

struct Res {
    status: StatusCode,
    headers: HeaderMap,
    body: Value,
    text: String,
}

impl Ctx {
    fn new(db: &PgPool) -> Self {
        let outbox = Arc::new(Outbox::default());
        Self {
            db: db.clone(),
            sms: outbox.clone(),
            outbox,
        }
    }

    fn app(&self) -> Router {
        let mut state = AppState::new(self.db.clone(), config());
        state.sms = self.sms.clone();
        api::router(state)
    }

    async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        bearer: Option<&str>,
        ip: &str,
    ) -> Res {
        let mut req = Request::builder()
            .method(method)
            .uri(path)
            .header("x-test-client-ip", ip);
        if let Some(t) = bearer {
            req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        let req = match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(b.to_string())),
            None => req.body(Body::empty()),
        }
        .unwrap();
        let res = self.app().oneshot(req).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        Res {
            status,
            headers,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            text: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    async fn request_code_from(&self, phone: &str, ip: &str) -> Res {
        self.call(
            Method::POST,
            "/driver/sign-in/code",
            Some(json!({"phone": phone})),
            None,
            ip,
        )
        .await
    }

    async fn request_code(&self, phone: &str) -> Res {
        self.request_code_from(phone, IP).await
    }

    async fn sign_in_from(&self, phone: &str, code: &str, ip: &str) -> Res {
        self.call(
            Method::POST,
            "/driver/sign-in",
            Some(json!({"phone": phone, "code": code})),
            None,
            ip,
        )
        .await
    }

    async fn sign_in_with(&self, phone: &str, code: &str) -> Res {
        self.sign_in_from(phone, code, IP).await
    }

    /// The last code sent to `e164`.
    fn last_code(&self, e164: &str) -> String {
        self.outbox
            .0
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|(p, _)| p == e164)
            .map(|(_, c)| c.clone())
            .expect("a code was sent")
    }

    /// Requests a code and signs in with it; returns the response.
    async fn sign_in(&self, phone: &str) -> Res {
        let res = self.request_code(phone).await;
        assert_eq!(res.status, StatusCode::ACCEPTED, "{}", res.body);
        let e164 = res.body["phone"].as_str().unwrap().to_string();
        let res = self.sign_in_with(phone, &self.last_code(&e164)).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
        res
    }

    async fn sign_out(&self, token: &str) -> Res {
        self.call(Method::POST, "/driver/sign-out", None, Some(token), IP)
            .await
    }
}

fn error_code(res: &Res) -> &str {
    res.body["error"]["code"].as_str().unwrap_or("")
}

/// A code that is not `correct`.
fn wrong(correct: &str) -> &'static str {
    if correct == "000000" {
        "111111"
    } else {
        "000000"
    }
}

fn retry_after(res: &Res) -> u64 {
    res.headers[header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap()
}

// --- The flow ---

#[sqlx::test]
async fn a_new_number_signs_in_and_a_second_sign_in_reaches_the_same_driver(db: PgPool) {
    let ctx = Ctx::new(&db);
    let res = ctx.request_code(PHONE).await;
    assert_eq!(res.status, StatusCode::ACCEPTED, "{}", res.body);
    assert_eq!(res.body["phone"], E164);
    assert!(res.body["expires_at"].is_string());
    let code = ctx.last_code(E164);
    assert!(secrets::is_sign_in_code(&code), "{code}");
    // The code is sent, never returned.
    assert!(!res.text.contains(&code));

    let first = ctx.sign_in_with(PHONE, &code).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(first.body["token_type"], "Bearer");
    assert!(first.body["expires_at"].is_string());
    assert_eq!(first.body["driver"]["phone"], E164);
    let driver_id = first.body["driver"]["id"].as_str().unwrap().to_string();
    let first_token = first.body["token"].as_str().unwrap().to_string();

    // Written another way, the number reaches the same driver.
    let second = ctx.sign_in("+234 803 123 4567").await;
    assert_eq!(second.body["driver"]["id"], driver_id);
    assert_eq!(
        second.body["driver"]["created_at"],
        first.body["driver"]["created_at"]
    );
    assert_ne!(second.body["token"], first_token);

    let drivers: i64 = sqlx::query_scalar("SELECT count(*) FROM drivers")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(drivers, 1);

    // Both sessions work.
    for token in [first_token.as_str(), second.body["token"].as_str().unwrap()] {
        assert_eq!(ctx.sign_out(token).await.status, StatusCode::NO_CONTENT);
    }
}

#[sqlx::test]
async fn the_answer_is_the_same_for_known_and_unknown_numbers(db: PgPool) {
    let ctx = Ctx::new(&db);
    ctx.sign_in(PHONE).await;
    let known = ctx.request_code(PHONE).await;
    let unknown = ctx.request_code("0905 555 0101").await;
    assert_eq!(known.status, unknown.status);
    let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&known.body), keys(&unknown.body));
    // No driver is created by asking for a code.
    let drivers: i64 = sqlx::query_scalar("SELECT count(*) FROM drivers")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(drivers, 1);
}

#[sqlx::test]
async fn numbers_that_are_not_nigerian_mobiles_are_refused(db: PgPool) {
    let ctx = Ctx::new(&db);
    for phone in ["+44 7911 123456", "01 234 5678", "not a number", ""] {
        let res = ctx.request_code(phone).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{phone}");
        assert_eq!(error_code(&res), "invalid_request");
        assert_eq!(res.body["error"]["details"]["fields"]["phone"], "format");
        let res = ctx.sign_in_with(phone, "123456").await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{phone}");
    }
    assert!(ctx.outbox.0.lock().unwrap().is_empty());
    // A malformed body is refused without repeating it.
    let res = ctx
        .call(
            Method::POST,
            "/driver/sign-in",
            Some(json!({"phone": PHONE, "code": 987654})),
            None,
            IP,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(!res.text.contains("987654"), "{}", res.text);
}

// --- Refused codes ---

#[sqlx::test]
async fn a_wrong_code_is_refused_and_the_right_one_still_works(db: PgPool) {
    let ctx = Ctx::new(&db);
    ctx.request_code(PHONE).await;
    let code = ctx.last_code(E164);
    for bad in [wrong(&code), "12345", "abcdef", ""] {
        let res = ctx.sign_in_with(PHONE, bad).await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{bad}");
        assert_eq!(error_code(&res), "invalid_code");
    }
    let res = ctx.sign_in_with(PHONE, &code).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

#[sqlx::test]
async fn an_expired_code_is_refused(db: PgPool) {
    let ctx = Ctx::new(&db);
    ctx.request_code(PHONE).await;
    sqlx::query("UPDATE driver_sign_in_codes SET expires_at = now() - interval '1 second'")
        .execute(&db)
        .await
        .unwrap();
    let res = ctx.sign_in_with(PHONE, &ctx.last_code(E164)).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(error_code(&res), "invalid_code");
}

#[sqlx::test]
async fn codes_expire_after_the_configured_time(db: PgPool) {
    let ctx = Ctx::new(&db);
    let res = ctx.request_code(PHONE).await;
    let ttl: f64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM expires_at - created_at)::float8 FROM driver_sign_in_codes",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!((ttl - 300.0).abs() < 1.0, "{ttl}");
    assert!(res.body["expires_at"].is_string());
}

#[sqlx::test]
async fn a_code_works_only_once(db: PgPool) {
    let ctx = Ctx::new(&db);
    ctx.request_code(PHONE).await;
    let code = ctx.last_code(E164);
    assert_eq!(ctx.sign_in_with(PHONE, &code).await.status, StatusCode::OK);
    let again = ctx.sign_in_with(PHONE, &code).await;
    assert_eq!(again.status, StatusCode::UNAUTHORIZED);
    assert_eq!(error_code(&again), "invalid_code");
}

#[sqlx::test]
async fn a_newer_code_replaces_the_older_one(db: PgPool) {
    let ctx = Ctx::new(&db);
    ctx.request_code(PHONE).await;
    let old = ctx.last_code(E164);
    ctx.request_code(PHONE).await;
    let new = ctx.last_code(E164);
    if old != new {
        let res = ctx.sign_in_with(PHONE, &old).await;
        assert_eq!(error_code(&res), "invalid_code");
    }
    assert_eq!(ctx.sign_in_with(PHONE, &new).await.status, StatusCode::OK);
}

#[sqlx::test]
async fn a_code_for_one_number_does_not_sign_in_another(db: PgPool) {
    let ctx = Ctx::new(&db);
    ctx.request_code(PHONE).await;
    ctx.request_code("0905 555 0101").await;
    let res = ctx
        .sign_in_with("0905 555 0101", &ctx.last_code(E164))
        .await;
    // Unless both numbers happened to get the same code.
    if ctx.last_code(E164) != ctx.last_code("+2349055550101") {
        assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    }
    let res = ctx
        .sign_in_with("0803 000 0000", &ctx.last_code(E164))
        .await;
    assert_eq!(error_code(&res), "invalid_code");
}

// --- Limits ---

#[sqlx::test]
async fn too_many_wrong_codes_give_429_and_use_the_code_up(db: PgPool) {
    let ctx = Ctx::new(&db);
    ctx.request_code(PHONE).await;
    let code = ctx.last_code(E164);
    for _ in 0..5 {
        let res = ctx.sign_in_with(PHONE, wrong(&code)).await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    }
    // Even the right code is refused now, from another address too.
    for ip in [IP, "198.51.100.1"] {
        let res = ctx.sign_in_from(PHONE, &code, ip).await;
        assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS, "{}", res.body);
        assert_eq!(error_code(&res), "rate_limited");
        assert!((1..=15 * 60).contains(&retry_after(&res)));
    }
    // After the window passes, the code itself no longer works: it allowed 5 wrong tries.
    sqlx::query("UPDATE staff_sign_in_failures SET created_at = now() - interval '16 minutes'")
        .execute(&db)
        .await
        .unwrap();
    let res = ctx.sign_in_with(PHONE, &code).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{}", res.body);
    assert_eq!(error_code(&res), "invalid_code");
    // A new code works.
    ctx.sign_in(PHONE).await;
}

#[sqlx::test]
async fn too_many_code_requests_give_429_until_the_window_passes(db: PgPool) {
    let ctx = Ctx::new(&db);
    for _ in 0..5 {
        assert_eq!(ctx.request_code(PHONE).await.status, StatusCode::ACCEPTED);
    }
    let res = ctx.request_code_from(PHONE, "198.51.100.1").await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(error_code(&res), "rate_limited");
    assert!((1..=15 * 60).contains(&retry_after(&res)));
    assert_eq!(ctx.outbox.0.lock().unwrap().len(), 5);
    // Another number is not affected.
    assert_eq!(
        ctx.request_code("0905 555 0101").await.status,
        StatusCode::ACCEPTED
    );
    sqlx::query("UPDATE staff_sign_in_failures SET created_at = now() - interval '16 minutes'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(ctx.request_code(PHONE).await.status, StatusCode::ACCEPTED);
}

#[sqlx::test]
async fn one_address_is_limited_across_numbers(db: PgPool) {
    let ctx = Ctx::new(&db);
    for i in 0..30 {
        let res = ctx.request_code(&format!("0803 000 {i:04}")).await;
        assert_eq!(res.status, StatusCode::ACCEPTED, "{i}");
    }
    let res = ctx.request_code("0803 000 9999").await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    // Another address is not affected.
    let res = ctx.request_code_from("0803 000 9999", "198.51.100.1").await;
    assert_eq!(res.status, StatusCode::ACCEPTED);
}

#[sqlx::test]
async fn driver_limits_do_not_touch_staff_sign_in(db: PgPool) {
    let ctx = Ctx::new(&db);
    for _ in 0..6 {
        ctx.request_code(PHONE).await;
    }
    // Staff sign-in from the same address still gets its own count.
    let res = ctx
        .call(
            Method::POST,
            "/staff/sign-in",
            Some(json!({"email": "nobody@example.test", "password": "whatever it is"})),
            None,
            IP,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(error_code(&res), "invalid_credentials");
}

#[sqlx::test]
async fn successful_sign_ins_do_not_count_against_the_limit(db: PgPool) {
    let ctx = Ctx::new(&db);
    for _ in 0..5 {
        ctx.sign_in(PHONE).await;
        sqlx::query("DELETE FROM staff_sign_in_failures WHERE scope = 'driver_code_request'")
            .execute(&db)
            .await
            .unwrap();
    }
    ctx.sign_in(PHONE).await;
}

// --- SMS delivery ---

#[sqlx::test]
async fn without_an_sms_provider_requests_answer_503_and_store_no_code(db: PgPool) {
    let mut ctx = Ctx::new(&db);
    ctx.sms = Arc::new(UnavailableSender);
    let res = ctx.request_code(PHONE).await;
    assert_eq!(res.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(error_code(&res), "sms_delivery_unavailable");
    let codes: i64 = sqlx::query_scalar("SELECT count(*) FROM driver_sign_in_codes")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(codes, 0);
}

#[sqlx::test]
async fn outside_development_the_sender_refuses(db: PgPool) {
    use base64::Engine;
    let key = base64::engine::general_purpose::STANDARD.encode([7u8; 32]);
    for env in ["test", "staging", "production"] {
        let config = Config::from_lookup(|name| match name {
            "API_ENV" => Some(env.into()),
            "TOTP_ENCRYPTION_KEY" => Some(key.clone()),
            _ => None,
        })
        .unwrap();
        let res = api::router(AppState::new(db.clone(), config))
            .oneshot(
                Request::post("/driver/sign-in/code")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(json!({"phone": PHONE}).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE, "{env}");
    }
}

// --- Sessions ---

#[sqlx::test]
async fn sign_out_ends_only_that_session(db: PgPool) {
    let ctx = Ctx::new(&db);
    let a = ctx.sign_in(PHONE).await.body["token"]
        .as_str()
        .unwrap()
        .to_string();
    let b = ctx.sign_in(PHONE).await.body["token"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(ctx.sign_out(&a).await.status, StatusCode::NO_CONTENT);
    let res = ctx.sign_out(&a).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(error_code(&res), "unauthenticated");
    assert_eq!(ctx.sign_out(&b).await.status, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn missing_made_up_and_idle_tokens_are_unauthenticated(db: PgPool) {
    let ctx = Ctx::new(&db);
    let res = ctx
        .call(Method::POST, "/driver/sign-out", None, None, IP)
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(error_code(&res), "unauthenticated");
    let (fake, _) = secrets::new_token();
    for token in [fake.as_str(), "garbage"] {
        assert_eq!(ctx.sign_out(token).await.status, StatusCode::UNAUTHORIZED);
    }

    let token = ctx.sign_in(PHONE).await.body["token"]
        .as_str()
        .unwrap()
        .to_string();
    let idle_days: f64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM expires_at - last_used_at)::float8 / 86400 FROM driver_sessions",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!((idle_days - 30.0).abs() < 0.01, "{idle_days}");
    sqlx::query("UPDATE driver_sessions SET expires_at = now() - interval '1 second'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(ctx.sign_out(&token).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn driver_and_staff_tokens_only_work_on_their_own_endpoints(db: PgPool) {
    let ctx = Ctx::new(&db);
    let driver_token = ctx.sign_in(PHONE).await.body["token"]
        .as_str()
        .unwrap()
        .to_string();

    // A staff session: create-admin, enrolment and the first code.
    let created = admin::create_admin(&db, &config().staff_auth, "admin@example.test", "Admin")
        .await
        .unwrap();
    let start = ctx
        .call(
            Method::POST,
            "/staff/enrolment",
            Some(json!({"token": created.enrolment_token, "password": "correct horse battery staple"})),
            None,
            IP,
        )
        .await;
    let secret =
        totp_rs::Secret::try_from_base32(start.body["totp"]["secret"].as_str().unwrap()).unwrap();
    let totp = secrets::totp(secret.as_ref().to_vec(), "admin@example.test").unwrap();
    let done = ctx
        .call(
            Method::POST,
            "/staff/sign-in/verify",
            Some(json!({"challenge": start.body["challenge"], "code": totp.generate(secrets::unix_now()).to_string()})),
            None,
            IP,
        )
        .await;
    assert_eq!(done.status, StatusCode::OK, "{}", done.body);
    let staff_token = done.body["token"].as_str().unwrap().to_string();

    // A driver token on staff endpoints.
    for (method, path) in [
        (Method::GET, "/staff/me"),
        (Method::POST, "/staff/sign-out"),
    ] {
        let res = ctx.call(method, path, None, Some(&driver_token), IP).await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(error_code(&res), "unauthenticated");
    }
    // A staff token on a driver endpoint.
    let res = ctx.sign_out(&staff_token).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(error_code(&res), "unauthenticated");

    // Both still work where they belong.
    let res = ctx
        .call(Method::GET, "/staff/me", None, Some(&staff_token), IP)
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(
        ctx.sign_out(&driver_token).await.status,
        StatusCode::NO_CONTENT
    );
}

// --- Nothing secret is stored or returned ---

#[sqlx::test]
async fn the_database_holds_no_code_or_token(db: PgPool) {
    let ctx = Ctx::new(&db);
    ctx.request_code(PHONE).await;
    let code = ctx.last_code(E164);
    let wrong_code = wrong(&code);
    ctx.sign_in_with(PHONE, wrong_code).await;
    let res = ctx.sign_in_with(PHONE, &code).await;
    let token = res.body["token"].as_str().unwrap().to_string();
    // The response holds the token, never the code.
    assert!(!res.text.contains(&code));
    ctx.request_code(PHONE).await;
    let pending = ctx.last_code(E164);

    let mut dump = String::new();
    for sql in [
        "SELECT row_to_json(t)::text FROM drivers t",
        "SELECT row_to_json(t)::text FROM driver_sign_in_codes t",
        "SELECT row_to_json(t)::text FROM driver_sessions t",
        "SELECT row_to_json(t)::text FROM staff_sign_in_failures t",
    ] {
        let rows: Vec<String> = sqlx::query_scalar(sql).fetch_all(&db).await.unwrap();
        assert!(!rows.is_empty(), "rows to check: {sql}");
        dump.push_str(&rows.join("\n"));
    }
    assert!(
        !dump.contains(&token),
        "the database contains the session token"
    );
    for c in [code.as_str(), pending.as_str(), wrong_code] {
        assert!(!dump.contains(&format!("\"{c}\"")), "a code was stored");
    }
}
