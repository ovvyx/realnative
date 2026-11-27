//! UI-scoped platform contract: the system's in-app rating prompt (App Store / Google Play). The
//! system decides whether it actually shows (a few times a year at most) and never tells whether the
//! user rated: ask at a good moment, once in a while.
use realnative::rn;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum ReviewError {
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

// Unexpected errors thrown by an adapter arrive as this variant.
impl From<uniffi::UnexpectedUniFFICallbackError> for ReviewError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// UI-scoped: the prompt shows over the app's window.
#[rn::platform(scope = "ui")]
pub trait Review: Send + Sync {
    /// The prompt can be asked for here (iOS: a window to show it in; Android: Google Play is
    /// installed).
    async fn is_available(&self) -> Result<bool, ReviewError>;
    /// Asks for the prompt. iOS: true once the request is made; Android: true when the flow finished
    /// (shown or not). Neither says whether the user rated.
    async fn request_review(&self) -> Result<bool, ReviewError>;
}
