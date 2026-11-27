//! Push notifications straight from the platform: Apple Push Notification service on iOS (no SDK in
//! between), Firebase Cloud Messaging on Android (the platform's push channel). The app sends the
//! token to its server, which sends through APNs or FCM. (`firebase_push` has the same contract with
//! FCM tokens on both platforms.)
use realnative::rn;
use std::collections::HashMap;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum PushError {
    /// Push is not available here (the iOS simulator gives no APNs token; no Google Play services).
    #[error("push unavailable: {detail}")]
    Unavailable { detail: String },
    /// This platform has no such call.
    #[error("not on this platform: {detail}")]
    Unsupported { detail: String },
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

// Unexpected errors thrown by an adapter arrive as this variant.
impl From<uniffi::UnexpectedUniFFICallbackError> for PushError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushPermission {
    Granted,
    /// iOS: delivered quietly to the notification center until the user decides.
    Provisional,
    Denied,
    NotDetermined,
}

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    /// An APNs device token (hex): send through APNs.
    Apns,
    /// A Firebase Cloud Messaging registration token: send through FCM.
    Fcm,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct PushToken {
    pub token: String,
    pub kind: TokenKind,
}

/// A push as the app sees it.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct PushMessage {
    pub id: String,
    /// Empty for a data-only push.
    pub title: String,
    pub body: String,
    /// The picture sent with it, if any.
    pub image_url: String,
    /// The custom keys the server sent.
    pub data: HashMap<String, String>,
}

#[derive(uniffi::Enum, Clone, Debug, PartialEq)]
pub enum PushEvent {
    /// Arrived while the app runs (shown as a banner too, unless it is data-only).
    Received { message: PushMessage },
    /// The user tapped it.
    Opened { message: PushMessage },
    /// The token changed: send the new one to the server.
    TokenChanged { token: PushToken },
}

/// UI-scoped: asking for permission needs the visible UI. The tap that started the app is kept from
/// launch (`opened_message`).
#[rn::platform(scope = "ui")]
pub trait Push: Send + Sync {
    /// Asks the user (the system prompt the first time); the answer.
    async fn request_permission(&self) -> Result<PushPermission, PushError>;
    async fn permission(&self) -> Result<PushPermission, PushError>;
    /// Registers with the push service and returns the token (waits for it).
    async fn token(&self) -> Result<PushToken, PushError>;
    /// Stops this install from receiving pushes (signing out); a later `token` registers again.
    async fn delete_token(&self) -> Result<(), PushError>;
    /// The push whose tap started the app, once.
    async fn opened_message(&self) -> Result<Option<PushMessage>, PushError>;
    /// Waits for the next push event. Call it in a loop while the UI exists.
    async fn next_event(&self) -> Result<PushEvent, PushError>;
    /// The number on the app icon (0 clears it). Android: launchers show their own dot.
    async fn set_badge(&self, count: u32) -> Result<(), PushError>;
    /// FCM topics; `Unsupported` with APNs tokens.
    async fn subscribe(&self, topic: String) -> Result<(), PushError>;
    async fn unsubscribe(&self, topic: String) -> Result<(), PushError>;
}
