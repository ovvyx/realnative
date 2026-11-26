//! UI-scoped platform contract: let the user pick one image from the photo library or take one with
//! the camera (the system pickers: `PHPickerViewController` / Android Photo Picker; the system camera:
//! `UIImagePickerController` / `ACTION_IMAGE_CAPTURE`).
use realnative::rn;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum PhotoPickerError {
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

// Unexpected errors thrown by an adapter arrive as this variant.
impl From<uniffi::UnexpectedUniFFICallbackError> for PhotoPickerError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// UI-scoped: the adapter is created by the generated root view and exists only while the UI does.
#[rn::platform(scope = "ui")]
pub trait PhotoPicker: Send + Sync {
    /// Shows the system photo picker. Returns the path of a copy of the picked image in the app's
    /// temporary/cache directory (the caller may delete it), or `None` if the user cancelled.
    async fn pick_image(&self) -> Result<Option<String>, PhotoPickerError>;
    /// Opens the camera to take one photo. Returns the path of the photo (JPEG) in the app's
    /// temporary/cache directory, or `None` if the user cancelled. Fails on a device without a
    /// camera (the iOS simulator). iOS needs `NSCameraUsageDescription` in the app's Info.plist.
    async fn take_photo(&self) -> Result<Option<String>, PhotoPickerError>;
}
