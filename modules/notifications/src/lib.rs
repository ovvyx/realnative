//! Local notifications: schedule, cancel, list; tapping one opens a deep link of the app
//! (`.link(..)` in `#[rn::app]`). iOS `UNUserNotificationCenter`, Android `NotificationManager` with
//! WorkManager for delays.
use realnative::rn;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum NotificationError {
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

impl From<uniffi::UnexpectedUniFFICallbackError> for NotificationError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// One notification.
#[derive(Debug, Clone, uniffi::Record)]
pub struct Notification {
    /// Scheduling the same id again replaces it; `cancel` takes it.
    pub id: String,
    pub title: String,
    pub body: String,
    /// Seconds from now (`0`: at once).
    pub delay_seconds: f64,
    /// A deep link of the app opened when the user taps the notification (`myapp://projects/7`).
    pub link: Option<String>,
}

/// UI-scoped: asking for permission needs the visible UI (Android activity, iOS alert).
#[rn::platform(scope = "ui")]
pub trait Notifications: Send + Sync {
    /// Asks the user once (the system prompt); `true` when the app may show notifications.
    async fn request_permission(&self) -> Result<bool, NotificationError>;
    async fn schedule(&self, notification: Notification) -> Result<(), NotificationError>;
    /// Removes a scheduled or shown notification.
    async fn cancel(&self, id: String) -> Result<(), NotificationError>;
    /// Ids of the notifications scheduled and not shown yet.
    async fn pending(&self) -> Result<Vec<String>, NotificationError>;
}
