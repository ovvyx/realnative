//! UI-scoped platform contract: Sign in with Google. iOS: the Google Sign-In SDK; Android: Credential
//! Manager ("Sign in with Google" button flow). Returns Google's ID token for the app's server, which
//! verifies it (signature, `aud` = the server client ID, `nonce`).
use realnative::rn;

uniffi::setup_scaffolding!();

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GoogleSignInRequest {
    /// OAuth client ID of type "Web application": the audience of the ID token (both platforms).
    pub server_client_id: String,
    /// OAuth client ID of type "iOS" (iOS only; Android finds its client by package and signature).
    /// Its reversed form must be a URL scheme of the app (`[links] schemes` in `realnative.toml`).
    pub ios_client_id: String,
    /// Put into the token's `nonce` claim as is; the server compares it.
    pub nonce: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GoogleCredential {
    /// The ID token (JWT) to send to the server. The account ID is its `sub` claim.
    pub id_token: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub given_name: Option<String>,
    pub family_name: Option<String>,
    pub picture_url: Option<String>,
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum GoogleSignInError {
    /// The user closed the sheet.
    #[error("cancelled")]
    Cancelled,
    /// Sign-in cannot run here: no Google account or Google Play services (Android), the URL scheme
    /// is missing (iOS), no window to show it in.
    #[error("unavailable: {detail}")]
    Unavailable { detail: String },
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

// Unexpected errors thrown by an adapter arrive as this variant.
impl From<uniffi::UnexpectedUniFFICallbackError> for GoogleSignInError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// UI-scoped: the sign-in sheet shows over the app's window.
#[rn::platform(scope = "ui")]
pub trait GoogleSignIn: Send + Sync {
    /// Shows Google's account picker and returns the chosen account's ID token.
    async fn sign_in(&self, request: GoogleSignInRequest) -> Result<GoogleCredential, GoogleSignInError>;
    /// Forgets the signed-in account on the device (the next sign-in shows the picker again). The
    /// app's own session is the app's business.
    async fn sign_out(&self) -> Result<(), GoogleSignInError>;
}
