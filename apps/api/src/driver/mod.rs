//! Drivers (J-04): phone sign-in and sessions (TASK-010). Later driver features (the
//! application, vehicle, documents and payout account) build on [`DriverIdentity`].
//!
//! A driver endpoint takes [`DriverIdentity`] as an extractor; without a valid driver session
//! it answers 401 `unauthenticated`. Driver routes are added in [`routes`], which puts the
//! driver sign-in layer ([`session::authenticate`]) on them and on nothing else.

pub mod phone;
pub mod session;
pub mod sign_in;
pub mod sms;

use axum::{Router, middleware, routing::post};

pub use session::DriverIdentity;

use crate::state::AppState;

/// Every driver route, behind the driver sign-in layer.
pub fn routes(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/driver/sign-in/code", post(sign_in::request_code))
        .route("/driver/sign-in", post(sign_in::sign_in))
        .route("/driver/sign-out", post(sign_in::sign_out))
        .route_layer(middleware::from_fn_with_state(state, session::authenticate))
}
