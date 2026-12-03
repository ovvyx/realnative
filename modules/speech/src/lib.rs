//! Platform contract: text to speech with the system voices (`AVSpeechSynthesizer` on iOS,
//! `TextToSpeech` on Android).
use realnative::rn;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum SpeechError {
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

impl From<uniffi::UnexpectedUniFFICallbackError> for SpeechError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

#[rn::platform]
pub trait Speech: Send + Sync {
    /// Speaks `text` with a system voice for `language` (a BCP 47 tag: `de-DE`; on Android the one
    /// chosen for it in the system settings, on iOS the same region first, then the higher quality)
    /// at `rate` (1.0 = the platform's normal speed). Completes when the text is spoken or `stop` was
    /// called. `false`: no voice for the language (nothing said).
    async fn speak(&self, text: String, language: String, rate: f64) -> Result<bool, SpeechError>;
    /// Starts the engine and loads the voice for `language` now, so the first `speak` starts at once
    /// (on Android the engine and a voice can take seconds the first time). Call it when a screen that
    /// speaks appears. `false`: no voice for the language.
    async fn prepare(&self, language: String) -> Result<bool, SpeechError>;
    /// Stops speaking at once (the running `speak` completes).
    fn stop(&self);
}
