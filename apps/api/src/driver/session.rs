//! Driver sessions: opaque 256-bit tokens sent as `Authorization: Bearer <token>`, stored
//! only as their SHA-256 hash in `driver_sessions` (separate from `staff_sessions`). A session
//! is refused once revoked or once unused for `DRIVER_SESSION_IDLE_TIMEOUT_MINUTES`.
//!
//! [`authenticate`] is the driver sign-in layer: the only code that puts a [`DriverIdentity`]
//! on a request. It runs only on driver routes, and the staff layer only on staff routes, so
//! a driver token never works on a staff endpoint or the reverse.

use std::time::Duration;

use axum::{
    extract::{FromRequestParts, Request, State},
    http::{header, request::Parts},
    middleware::Next,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{auth::secrets, error::ApiError, state::AppState};

/// The signed-in driver. Driver endpoints take it as an extractor; without a valid driver
/// session they answer 401 `unauthenticated`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DriverIdentity {
    pub driver_id: Uuid,
}

impl<S: Send + Sync> FromRequestParts<S> for DriverIdentity {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<DriverIdentity>()
            .copied()
            .ok_or_else(ApiError::unauthenticated)
    }
}

/// The driver session the current request was authenticated with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentDriverSession {
    pub id: Uuid,
}

/// A session just created; its token is shown to the client once and never stored.
pub struct NewSession {
    pub id: Uuid,
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

/// Creates a session for `driver_id` inside `tx`.
pub async fn create(
    tx: &mut Transaction<'_, Postgres>,
    driver_id: Uuid,
    idle_timeout: Duration,
) -> Result<NewSession, sqlx::Error> {
    let (token, hash) = secrets::new_token();
    let (id, expires_at): (Uuid, DateTime<Utc>) = sqlx::query_as(
        "INSERT INTO driver_sessions (token_hash, driver_id, expires_at)
         VALUES ($1, $2, now() + make_interval(secs => $3))
         RETURNING id, expires_at",
    )
    .bind(&hash[..])
    .bind(driver_id)
    .bind(idle_timeout.as_secs_f64())
    .fetch_one(&mut **tx)
    .await?;
    Ok(NewSession {
        id,
        token,
        expires_at,
    })
}

fn bearer(req: &Request) -> Option<&str> {
    let value = req.headers().get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

/// Middleware for driver routes: when the request carries a valid driver session token,
/// records the use (moving the idle expiry forward) and puts the [`DriverIdentity`] and
/// [`CurrentDriverSession`] on the request. Otherwise the request goes on without them.
pub async fn authenticate(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    // Only this layer may set these; drop anything already there.
    req.extensions_mut().remove::<DriverIdentity>();
    req.extensions_mut().remove::<CurrentDriverSession>();

    if let Some(hash) = bearer(&req).and_then(secrets::token_hash) {
        let idle = state.config.driver_auth.session_idle_timeout;
        let row: Result<Option<(Uuid, Uuid)>, sqlx::Error> = sqlx::query_as(
            "UPDATE driver_sessions
             SET last_used_at = now(), expires_at = now() + make_interval(secs => $2)
             WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > now()
             RETURNING id, driver_id",
        )
        .bind(&hash[..])
        .bind(idle.as_secs_f64())
        .fetch_optional(&state.db)
        .await;
        match row {
            Ok(Some((id, driver_id))) => {
                req.extensions_mut().insert(CurrentDriverSession { id });
                req.extensions_mut().insert(DriverIdentity { driver_id });
            }
            Ok(None) => {}
            Err(e) => return ApiError::from(e).into_response(),
        }
    }
    next.run(req).await
}
