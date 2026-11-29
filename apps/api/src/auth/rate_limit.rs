//! Sign-in attempts per account and per client IP address, counted separately for each
//! [`Limit`] scope: staff sign-in (`STAFF_SIGNIN_MAX_ATTEMPTS` per
//! `STAFF_SIGNIN_WINDOW_MINUTES`), driver code requests and driver code checks (the
//! `DRIVER_*` settings in `config.rs`).
//!
//! Each attempt is recorded as a failure *before* the password or code is checked, then
//! counted; the row is removed again when the check succeeds. Concurrent guesses therefore
//! see each other, so a burst cannot get more than the allowed number of checks. Attempts
//! that always count (driver code requests) are never marked as succeeded.

use std::time::Duration;

use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use sqlx::PgPool;

use crate::error::ApiError;

/// What is limited, and how much. Each scope is counted on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit {
    /// Stored with each attempt, e.g. `staff_sign_in`.
    pub scope: &'static str,
    /// Attempts allowed per account within the window.
    pub per_account: u32,
    /// Attempts allowed per client IP address within the window.
    pub per_ip: u32,
    pub window: Duration,
}

/// An attempt in progress; [`Attempt::succeeded`] removes it from the count.
#[must_use]
pub struct Attempt {
    id: i64,
}

/// 429 `rate_limited`, with `Retry-After` in seconds.
pub struct RateLimited {
    pub retry_after: Duration,
}

impl IntoResponse for RateLimited {
    fn into_response(self) -> Response {
        let mut headers = HeaderMap::new();
        let secs = self.retry_after.as_secs().max(1);
        headers.insert(header::RETRY_AFTER, HeaderValue::from(secs));
        let error = ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "Too many sign-in attempts. Please wait and try again.",
        )
        .with_details(serde_json::json!({ "retry_after_seconds": secs }));
        (headers, error).into_response()
    }
}

pub enum Outcome {
    Allowed(Attempt),
    Limited(RateLimited),
}

/// Records an attempt for `account_key` (a lower-cased email, an E.164 phone number) from
/// `ip` under `limit`, and decides whether it may go ahead.
pub async fn begin(
    db: &PgPool,
    limit: &Limit,
    account_key: &str,
    ip: &str,
) -> Result<Outcome, sqlx::Error> {
    let window = limit.window.as_secs_f64();
    sqlx::query(
        "DELETE FROM staff_sign_in_failures
         WHERE scope = $1 AND created_at < now() - make_interval(secs => $2)",
    )
    .bind(limit.scope)
    .bind(window)
    .execute(db)
    .await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO staff_sign_in_failures (scope, account_key, ip) VALUES ($1, $2, $3)
         RETURNING id",
    )
    .bind(limit.scope)
    .bind(account_key)
    .bind(ip)
    .fetch_one(db)
    .await?;
    // Attempts in the window for this account and this IP, and the seconds until the
    // oldest of each leaves the window.
    let (by_account, by_ip, account_wait, ip_wait): (i64, i64, Option<f64>, Option<f64>) =
        sqlx::query_as(
            "WITH recent AS (
                 SELECT account_key, ip, created_at FROM staff_sign_in_failures
                 WHERE scope = $4 AND created_at >= now() - make_interval(secs => $3)
                   AND (account_key = $1 OR ip = $2)
             )
             SELECT
                 count(*) FILTER (WHERE account_key = $1),
                 count(*) FILTER (WHERE ip = $2),
                 extract(epoch FROM min(created_at) FILTER (WHERE account_key = $1)
                     + make_interval(secs => $3) - now())::float8,
                 extract(epoch FROM min(created_at) FILTER (WHERE ip = $2)
                     + make_interval(secs => $3) - now())::float8
             FROM recent",
        )
        .bind(account_key)
        .bind(ip)
        .bind(window)
        .bind(limit.scope)
        .fetch_one(db)
        .await?;
    let (max_account, max_ip) = (i64::from(limit.per_account), i64::from(limit.per_ip));
    if by_account > max_account || by_ip > max_ip {
        // A refused attempt is not counted, so waiting out the window always works.
        delete(db, id).await?;
        let mut wait: f64 = 0.0;
        if by_account > max_account {
            wait = wait.max(account_wait.unwrap_or(0.0));
        }
        if by_ip > max_ip {
            wait = wait.max(ip_wait.unwrap_or(0.0));
        }
        tracing::warn!(%ip, scope = limit.scope, "sign-in rate limited");
        return Ok(Outcome::Limited(RateLimited {
            retry_after: Duration::from_secs_f64(wait.max(1.0).ceil()),
        }));
    }
    Ok(Outcome::Allowed(Attempt { id }))
}

impl Attempt {
    /// The password or code was right: the attempt does not count.
    pub async fn succeeded(self, db: &PgPool) -> Result<(), sqlx::Error> {
        delete(db, self.id).await
    }

    /// The attempt failed and stays counted.
    pub fn failed(self) {}
}

async fn delete(db: &PgPool, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM staff_sign_in_failures WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// After a completed sign-in, the account's earlier failures in `limit`'s scope no longer
/// count (failures from the IP address still do).
pub async fn clear_account(
    db: &PgPool,
    limit: &Limit,
    account_key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM staff_sign_in_failures WHERE scope = $1 AND account_key = $2")
        .bind(limit.scope)
        .bind(account_key)
        .execute(db)
        .await?;
    Ok(())
}
