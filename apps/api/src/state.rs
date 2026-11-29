use std::sync::Arc;

use sqlx::PgPool;

use crate::{
    config::Config,
    driver::sms::{self, SmsSender},
    staff::invitation::{self, InvitationSender},
};

/// Shared by every handler. Cheap to clone.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    /// Delivers staff invitations; chosen by environment ([`invitation::for_config`]).
    pub invitations: Arc<dyn InvitationSender>,
    /// Sends driver sign-in codes; chosen by environment ([`sms::for_config`]).
    pub sms: Arc<dyn SmsSender>,
}

impl AppState {
    /// The state with the senders for the configured environment.
    pub fn new(db: PgPool, config: Config) -> Self {
        let invitations = invitation::for_config(&config);
        let sms = sms::for_config(&config);
        Self {
            db,
            config: Arc::new(config),
            invitations,
            sms,
        }
    }
}
