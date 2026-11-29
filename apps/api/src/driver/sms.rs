//! Sending driver sign-in codes by SMS through a swappable [`SmsSender`].
//!
//! No SMS provider is chosen yet (an open decision in docs/PRD.md), so the only senders are:
//! - [`DevelopmentLogSender`], used when `API_ENV=development`: logs the message, code
//!   included, at info level so a developer can sign in locally. It can only be built in
//!   development, so codes never reach deployed logs.
//! - [`UnavailableSender`], used in every other environment: refuses, so
//!   `POST /driver/sign-in/code` answers 503 `sms_delivery_unavailable` and stores no code.
//!
//! Adding a provider: implement [`SmsSender`] and choose it in [`for_config`]. Codes, expiry,
//! attempts and rate limits do not change.

use std::{future::Future, pin::Pin, sync::Arc};

use chrono::{DateTime, Utc};

use crate::config::{AppEnv, Config};

/// A sign-in code to deliver. No Debug: holds the code.
pub struct SignInCodeMessage {
    /// E.164, e.g. `+2348031234567`.
    pub phone: String,
    /// The 6-digit code. Only its keyed hash is stored.
    pub code: String,
    pub expires_at: DateTime<Utc>,
}

impl SignInCodeMessage {
    /// The text sent to the phone.
    pub fn text(&self) -> String {
        let minutes = ((self.expires_at - Utc::now()).num_seconds().max(60) + 59) / 60;
        format!(
            "Your Chitty Logistics sign-in code is {}. It expires in {minutes} minutes. Never share it with anyone.",
            self.code
        )
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SendError {
    /// No way to send SMS is configured in this environment.
    #[error("no SMS sender is configured in this environment")]
    Unavailable,
    /// The sender tried and failed. The message must not contain the code.
    #[error("sending the SMS failed: {0}")]
    Failed(String),
}

pub type SendFuture<'a> = Pin<Box<dyn Future<Output = Result<(), SendError>> + Send + 'a>>;

/// Delivers sign-in codes. Called inside the transaction that stores the code, before
/// commit: when sending fails, no code is stored.
pub trait SmsSender: Send + Sync {
    fn send<'a>(&'a self, message: &'a SignInCodeMessage) -> SendFuture<'a>;
}

/// The sender for an environment (see the module documentation).
pub fn for_config(config: &Config) -> Arc<dyn SmsSender> {
    match DevelopmentLogSender::new(config.env) {
        Some(sender) => Arc::new(sender),
        None => Arc::new(UnavailableSender),
    }
}

/// Logs messages, code included. Development only.
pub struct DevelopmentLogSender {
    _development_only: (),
}

impl DevelopmentLogSender {
    /// `None` outside `API_ENV=development`.
    pub fn new(env: AppEnv) -> Option<Self> {
        (env == AppEnv::Development).then_some(Self {
            _development_only: (),
        })
    }
}

impl SmsSender for DevelopmentLogSender {
    fn send<'a>(&'a self, message: &'a SignInCodeMessage) -> SendFuture<'a> {
        Box::pin(async move {
            tracing::info!(
                phone = %message.phone,
                expires_at = %message.expires_at.to_rfc3339(),
                text = %message.text(),
                "driver sign-in SMS (API_ENV=development, no SMS provider): send the code to POST /driver/sign-in"
            );
            Ok(())
        })
    }
}

/// Refuses every message: used where no SMS provider is configured.
pub struct UnavailableSender;

impl SmsSender for UnavailableSender {
    fn send<'a>(&'a self, _message: &'a SignInCodeMessage) -> SendFuture<'a> {
        Box::pin(async move {
            tracing::warn!(
                "driver sign-in code not sent: no SMS provider is configured in this environment"
            );
            Err(SendError::Unavailable)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message() -> SignInCodeMessage {
        SignInCodeMessage {
            phone: "+2348031234567".into(),
            code: "042137".into(),
            expires_at: Utc::now() + chrono::Duration::seconds(300),
        }
    }

    #[test]
    fn the_logging_sender_exists_only_in_development() {
        assert!(DevelopmentLogSender::new(AppEnv::Development).is_some());
        for env in [AppEnv::Test, AppEnv::Staging, AppEnv::Production] {
            assert!(DevelopmentLogSender::new(env).is_none(), "{env:?}");
        }
    }

    #[tokio::test]
    async fn the_unavailable_sender_refuses() {
        assert!(matches!(
            UnavailableSender.send(&message()).await,
            Err(SendError::Unavailable)
        ));
    }

    #[test]
    fn the_text_has_the_code_and_its_lifetime() {
        let text = message().text();
        assert!(text.contains("042137"), "{text}");
        assert!(text.contains("5 minutes"), "{text}");
    }
}
