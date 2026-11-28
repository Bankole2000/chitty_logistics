//! Driver sign-in with a phone number and a one-time code (FT-029; FR-015).
//!
//! - `POST /driver/sign-in/code` `{phone}`: sends a 6-digit code by SMS ([`super::sms`]). The
//!   answer is the same whether or not a driver has the number.
//! - `POST /driver/sign-in` `{phone, code}`: creates the driver on their first sign-in and
//!   returns an opaque session token, once.
//! - `POST /driver/sign-out`: revokes the current driver session.
//!
//! Codes are stored as a keyed hash ([`secrets::sign_in_code_hash`]), expire after
//! `DRIVER_OTP_TTL_SECONDS`, are single-use, are replaced by a newer code for the same number
//! and stop working after `DRIVER_OTP_MAX_ATTEMPTS` wrong tries. Code requests and wrong codes
//! are limited per phone number and per IP address ([`rate_limit`]).

use axum::{
    Extension, Json,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    phone,
    session::{self, CurrentDriverSession, DriverIdentity},
    sms::{SendError, SignInCodeMessage},
};
use crate::{
    auth::{
        rate_limit::{self, Outcome},
        secrets,
        sign_in::ClientIp,
    },
    error::{ApiError, ErrorBody, code_for_status},
    state::AppState,
};

// --- Requests and responses ---

#[derive(Debug, Deserialize, ToSchema)]
pub struct CodeRequest {
    /// A Nigerian mobile number, as typed: `0803 123 4567`, `+234 803 123 4567`, …
    #[schema(example = "0803 123 4567")]
    pub phone: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CodeSent {
    /// The number the code was sent to, in E.164 form.
    #[schema(example = "+2348031234567")]
    pub phone: String,
    /// When the code stops working.
    pub expires_at: DateTime<Utc>,
}

// No Debug: holds a secret.
#[derive(Deserialize, ToSchema)]
pub struct DriverSignInRequest {
    #[schema(example = "0803 123 4567")]
    pub phone: String,
    /// The 6-digit code from the SMS.
    #[schema(example = "123456")]
    pub code: String,
}

/// A driver account.
#[derive(Debug, Serialize, ToSchema)]
pub struct Driver {
    pub id: Uuid,
    /// The verified phone number, E.164.
    #[schema(example = "+2348031234567")]
    pub phone: String,
    pub created_at: DateTime<Utc>,
}

// No Debug: holds a secret.
#[derive(Serialize, ToSchema)]
pub struct DriverSessionResponse {
    /// Send as `Authorization: Bearer <token>` to driver endpoints. Returned once.
    pub token: String,
    #[schema(example = "Bearer")]
    pub token_type: &'static str,
    /// When the session ends if unused; each use moves it forward.
    pub expires_at: DateTime<Utc>,
    pub driver: Driver,
}

// --- Errors ---

/// The JSON body could not be read. The message never repeats the body (it may hold a code).
fn body<T>(r: Result<Json<T>, JsonRejection>) -> Result<T, ApiError> {
    r.map(|Json(v)| v).map_err(|e| {
        let status = e.status();
        ApiError::new(
            status,
            code_for_status(status),
            "The request body must be JSON with the documented fields.",
        )
    })
}

fn invalid_phone() -> ApiError {
    ApiError::new(
        StatusCode::UNPROCESSABLE_ENTITY,
        "invalid_request",
        "Enter a Nigerian mobile number, e.g. 0803 123 4567.",
    )
    .with_details(json!({"fields": {"phone": "format"}}))
}

fn invalid_code() -> ApiError {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "invalid_code",
        "The code is incorrect, has expired or was already used. Request a new code and try again.",
    )
}

fn delivery_error(e: SendError) -> ApiError {
    match e {
        SendError::Unavailable => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "sms_delivery_unavailable",
            "Sign-in codes can't be sent yet: no SMS provider is configured.",
        ),
        SendError::Failed(cause) => {
            tracing::error!(error = %cause, "driver sign-in SMS failed");
            ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "sms_delivery_failed",
                "The code could not be sent. Please try again.",
            )
        }
    }
}

/// Compares two hashes in time independent of where they differ.
fn same_hash(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

// --- Handlers ---

/// `POST /driver/sign-in/code`
#[utoipa::path(
    post,
    path = "/driver/sign-in/code",
    tag = "driver-auth",
    operation_id = "driver_sign_in_code",
    summary = "Send a sign-in code to a driver's phone",
    description = "Sends a 6-digit code by SMS to a Nigerian mobile number (normalised to E.164, `+234…`). The answer is the same whether or not a driver has this number; the driver is created when they first sign in. The code expires after `DRIVER_OTP_TTL_SECONDS` (default 300) and replaces any earlier code for the number. Requests are limited per number (`DRIVER_OTP_REQUESTS_PER_PHONE`) and per IP address (`DRIVER_SIGNIN_MAX_PER_IP`) within `DRIVER_SIGNIN_WINDOW_MINUTES`. Needs no authentication.",
    request_body = CodeRequest,
    responses(
        (status = 202, description = "The code was sent.", body = CodeSent),
        (status = 422, description = "`invalid_request`: not a Nigerian mobile number (`details.fields.phone`).", body = ErrorBody),
        (status = 429, description = "`rate_limited`: too many codes requested; see the `Retry-After` header.", body = ErrorBody, headers(("Retry-After" = u64, description = "Seconds until another request is allowed."))),
        (status = 503, description = "`sms_delivery_unavailable`: no SMS provider is configured in this environment. `sms_delivery_failed`: the provider failed. No code was stored.", body = ErrorBody),
    )
)]
pub async fn request_code(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    req: Result<Json<CodeRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let req = body(req)?;
    let phone = phone::normalise(&req.phone).ok_or_else(invalid_phone)?;
    let limit = state.config.driver_auth.code_request_limit();
    match rate_limit::begin(&state.db, &limit, &phone, &ip).await? {
        // Every request counts, sent or not.
        Outcome::Allowed(attempt) => attempt.failed(),
        Outcome::Limited(r) => return Ok(r.into_response()),
    }

    let code = secrets::new_sign_in_code();
    let id = Uuid::new_v4();
    let hash = secrets::sign_in_code_hash(
        &state.config.staff_auth.totp_encryption_key,
        id,
        &phone,
        &code,
    );
    let mut tx = state.db.begin().await?;
    // Only the newest code for a number works.
    sqlx::query(
        "UPDATE driver_sign_in_codes SET used_at = now() WHERE phone = $1 AND used_at IS NULL",
    )
    .bind(&phone)
    .execute(&mut *tx)
    .await?;
    let expires_at: DateTime<Utc> = sqlx::query_scalar(
        "INSERT INTO driver_sign_in_codes (id, phone, code_hash, expires_at)
         VALUES ($1, $2, $3, now() + make_interval(secs => $4))
         RETURNING expires_at",
    )
    .bind(id)
    .bind(&phone)
    .bind(&hash[..])
    .bind(state.config.driver_auth.code_ttl.as_secs_f64())
    .fetch_one(&mut *tx)
    .await?;
    let message = SignInCodeMessage {
        phone: phone.clone(),
        code,
        expires_at,
    };
    state.sms.send(&message).await.map_err(delivery_error)?;
    tx.commit().await?;

    Ok((StatusCode::ACCEPTED, Json(CodeSent { phone, expires_at })).into_response())
}

/// `POST /driver/sign-in`
#[utoipa::path(
    post,
    path = "/driver/sign-in",
    tag = "driver-auth",
    operation_id = "driver_sign_in",
    summary = "Sign a driver in with their phone number and code",
    description = "Checks the code sent by `POST /driver/sign-in/code` and returns a driver session token, once. Send it as `Authorization: Bearer <token>` to driver endpoints; it is refused after `DRIVER_SESSION_IDLE_TIMEOUT_MINUTES` without use (default 43200, 30 days). The first sign-in with a number creates the driver; later ones reach the same driver. Each code works once and stops working after `DRIVER_OTP_MAX_ATTEMPTS` wrong tries (default 5); wrong codes are also limited per number and per IP address. Needs no authentication.",
    request_body = DriverSignInRequest,
    responses(
        (status = 200, description = "Signed in.", body = DriverSessionResponse),
        (status = 401, description = "`invalid_code`: the code is wrong, expired, already used or replaced by a newer one, or there is no code for the number.", body = ErrorBody),
        (status = 422, description = "`invalid_request`: not a Nigerian mobile number (`details.fields.phone`).", body = ErrorBody),
        (status = 429, description = "`rate_limited`: too many wrong codes; see the `Retry-After` header.", body = ErrorBody, headers(("Retry-After" = u64, description = "Seconds until another attempt is allowed."))),
    )
)]
pub async fn sign_in(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    req: Result<Json<DriverSignInRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let req = body(req)?;
    let phone = phone::normalise(&req.phone).ok_or_else(invalid_phone)?;
    let limit = state.config.driver_auth.sign_in_limit();
    let attempt = match rate_limit::begin(&state.db, &limit, &phone, &ip).await? {
        Outcome::Allowed(a) => a,
        Outcome::Limited(r) => return Ok(r.into_response()),
    };
    let code = req.code.trim();
    if !secrets::is_sign_in_code(code) {
        attempt.failed();
        return Err(invalid_code());
    }
    let max_attempts =
        i32::try_from(state.config.driver_auth.code_max_attempts).unwrap_or(i32::MAX);

    let mut tx = state.db.begin().await?;
    // The newest open code for the number, locked so concurrent tries are checked one at a
    // time (a second try waits, then no longer sees a code that was used meanwhile).
    let open: Option<(Uuid, Vec<u8>)> = sqlx::query_as(
        "SELECT id, code_hash FROM driver_sign_in_codes
         WHERE phone = $1 AND used_at IS NULL AND expires_at > now() AND attempts < $2
         ORDER BY created_at DESC LIMIT 1
         FOR UPDATE",
    )
    .bind(&phone)
    .bind(max_attempts)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((code_id, stored)) = open else {
        attempt.failed();
        return Err(invalid_code());
    };
    let given = secrets::sign_in_code_hash(
        &state.config.staff_auth.totp_encryption_key,
        code_id,
        &phone,
        code,
    );
    if !same_hash(&stored, &given) {
        // The last allowed wrong try uses the code up.
        sqlx::query(
            "UPDATE driver_sign_in_codes
             SET attempts = attempts + 1,
                 used_at = CASE WHEN attempts + 1 >= $2 THEN now() ELSE used_at END
             WHERE id = $1",
        )
        .bind(code_id)
        .bind(max_attempts)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        attempt.failed();
        return Err(invalid_code());
    }

    sqlx::query(
        "UPDATE driver_sign_in_codes SET used_at = now(), attempts = attempts + 1 WHERE id = $1",
    )
    .bind(code_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO drivers (phone) VALUES ($1) ON CONFLICT (phone) DO NOTHING")
        .bind(&phone)
        .execute(&mut *tx)
        .await?;
    let (driver_id, created_at): (Uuid, DateTime<Utc>) =
        sqlx::query_as("SELECT id, created_at FROM drivers WHERE phone = $1")
            .bind(&phone)
            .fetch_one(&mut *tx)
            .await?;
    let new_session = session::create(
        &mut tx,
        driver_id,
        state.config.driver_auth.session_idle_timeout,
    )
    .await?;
    tx.commit().await?;
    attempt.succeeded(&state.db).await?;
    rate_limit::clear_account(&state.db, &limit, &phone).await?;
    tracing::info!(%driver_id, session_id = %new_session.id, "driver signed in");

    Ok(Json(DriverSessionResponse {
        token: new_session.token,
        token_type: "Bearer",
        expires_at: new_session.expires_at,
        driver: Driver {
            id: driver_id,
            phone,
            created_at,
        },
    })
    .into_response())
}

/// `POST /driver/sign-out`
#[utoipa::path(
    post,
    path = "/driver/sign-out",
    tag = "driver-auth",
    operation_id = "driver_sign_out",
    summary = "End the current driver session",
    description = "Revokes the driver session whose token the request carries; the token is refused from then on. Other sessions of the same driver are not affected. A staff token is refused.",
    security(("driver_session" = [])),
    responses(
        (status = 204, description = "Signed out."),
        (status = 401, description = "`unauthenticated`: no valid driver session.", body = ErrorBody),
    )
)]
pub async fn sign_out(
    State(state): State<AppState>,
    driver: DriverIdentity,
    Extension(current): Extension<CurrentDriverSession>,
) -> Result<StatusCode, ApiError> {
    sqlx::query(
        "UPDATE driver_sessions SET revoked_at = now()
         WHERE id = $1 AND driver_id = $2 AND revoked_at IS NULL",
    )
    .bind(current.id)
    .bind(driver.driver_id)
    .execute(&state.db)
    .await?;
    tracing::info!(driver_id = %driver.driver_id, session_id = %current.id, "driver signed out");
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_compare_by_content() {
        assert!(same_hash(&[1, 2, 3], &[1, 2, 3]));
        assert!(!same_hash(&[1, 2, 3], &[1, 2, 4]));
        assert!(!same_hash(&[1, 2], &[1, 2, 3]));
    }
}
