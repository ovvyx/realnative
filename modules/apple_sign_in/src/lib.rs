//! UI-scoped platform contract: Sign in with Apple. iOS: AuthenticationServices; Android: Apple's web
//! sign-in in an Auth Tab (a Custom Tab that hands the redirect back to the app). Returns Apple's
//! ID token for the app's server, which verifies it (signature, `aud`, `nonce`).
use realnative::rn;

uniffi::setup_scaffolding!();

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AppleSignInRequest {
    /// Put into the token's `nonce` claim as is; the server compares it.
    pub nonce: Option<String>,
    /// Ask for the name and e-mail. Apple gives them only on the first sign-in of an account. On
    /// Android this needs `web.return_url` (Apple then posts the result to the server).
    pub request_name_and_email: bool,
    /// Android: the web sign-in setup. `None`: Android reports `Unavailable`.
    pub web: Option<AppleWebSignIn>,
}

/// Apple's web sign-in (Android). Apple redirects to `redirect_uri`; the Auth Tab closes when the
/// browser reaches `return_url` and hands that URL (with the result) to the app.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AppleWebSignIn {
    /// The Services ID (Apple Developer: Identifiers, Services IDs): the token's audience on Android.
    pub services_id: String,
    /// An https URL registered as a Return URL of the Services ID.
    pub redirect_uri: String,
    /// Where the result reaches the app. `None`: `redirect_uri` itself (Apple appends the result
    /// after `#`, no server code needed, but no name or e-mail). Set: the server receives Apple's
    /// POST at `redirect_uri` and redirects to this https URL with `id_token`, `code`, `state` (and
    /// `user`) as query parameters.
    pub return_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AppleCredential {
    /// The ID token (JWT) to send to the server. The account ID is its `sub` claim.
    pub id_token: String,
    /// Authorization code, for servers that exchange it (refresh tokens, revoking on account
    /// deletion).
    pub authorization_code: Option<String>,
    /// iOS: the stable user identifier (`sub`). Android: `None`, read `sub` from the token.
    pub user_id: Option<String>,
    pub email: Option<String>,
    pub given_name: Option<String>,
    pub family_name: Option<String>,
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum AppleSignInError {
    /// The user closed the sheet or the tab.
    #[error("cancelled")]
    Cancelled,
    /// Sign-in cannot run here: no Apple ID on the device (iOS), no web setup or no browser with
    /// Auth Tab support (Android), no window to show it in.
    #[error("unavailable: {detail}")]
    Unavailable { detail: String },
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

// Unexpected errors thrown by an adapter arrive as this variant.
impl From<uniffi::UnexpectedUniFFICallbackError> for AppleSignInError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// UI-scoped: the sign-in sheet (iOS) or tab (Android) shows over the app's window.
#[rn::platform(scope = "ui")]
pub trait AppleSignIn: Send + Sync {
    async fn sign_in(&self, request: AppleSignInRequest) -> Result<AppleCredential, AppleSignInError>;
}
