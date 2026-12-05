//! Google Maps on iOS for the `maps` module: with this module in the app (an iOS-only dependency),
//! `map_view(id, "google", ..)` draws Google Maps on iOS as on Android. Same markers, circles, camera
//! and events (`maps::maps()`). The key: `GOOGLE_MAPS_IOS_API_KEY` in native/ios/Config/Local.xcconfig.
use realnative::rn;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum MapsGoogleError {
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

// Unexpected errors thrown by an adapter arrive as this variant.
impl From<uniffi::UnexpectedUniFFICallbackError> for MapsGoogleError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// UI-scoped: created with the UI, it makes Google Maps available to `map_view`.
#[rn::platform(scope = "ui")]
pub trait GoogleMapsIos: Send + Sync {
    /// The SDK has its key: `map_view(.., "google", ..)` draws Google Maps (else Apple Maps).
    async fn available(&self) -> Result<bool, MapsGoogleError>;
}

/// `"google"` when Google Maps can draw on iOS (the module is in the app and has its key), else `""`
/// (the platform's map): the `provider` for `map_view`. On Android the map is Google's anyway.
pub async fn provider() -> String {
    match google_maps_ios() {
        Some(g) if g.available().await.unwrap_or(false) => "google".into(),
        _ => String::new(),
    }
}
