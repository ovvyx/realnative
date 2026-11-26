//! Platform contract: text recognition from an image file (implemented by Vision / ML Kit adapters).
use realnative::rn;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum TextRecognitionError {
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

// Unexpected errors thrown by an adapter arrive as this variant.
impl From<uniffi::UnexpectedUniFFICallbackError> for TextRecognitionError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

#[rn::platform]
pub trait TextRecognizer: Send + Sync {
    /// Recognized text lines, top to bottom, exactly as the platform returns them.
    async fn recognize(&self, image_path: String) -> Result<Vec<String>, TextRecognitionError>;
}
