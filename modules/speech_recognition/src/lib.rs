//! Platform contract: speech to text with the system recognizer (`SFSpeechRecognizer` on iOS,
//! `android.speech.SpeechRecognizer` on Android).
use realnative::rn;
use std::sync::Arc;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum RecognitionError {
    /// No recognizer for the language on this device (or recognition is turned off).
    #[error("speech recognition is not available")]
    NotAvailable,
    /// The microphone or speech recognition permission was refused.
    #[error("no permission to record")]
    PermissionDenied,
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

impl From<uniffi::UnexpectedUniFFICallbackError> for RecognitionError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// Receives the transcription while the user speaks (each update replaces the previous text).
#[derive(uniffi::Object)]
pub struct Transcript {
    on_update: Box<dyn Fn(String) + Send + Sync>,
}

impl Transcript {
    pub fn new(on_update: impl Fn(String) + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self { on_update: Box::new(on_update) })
    }
}

#[uniffi::export]
impl Transcript {
    /// Called by the platform with the best transcription so far.
    pub fn update(&self, text: String) {
        (self.on_update)(text)
    }
}

/// UI-scoped: asking for the microphone needs the visible UI (Android activity, iOS alert).
#[rn::platform(scope = "ui")]
pub trait SpeechRecognizer: Send + Sync {
    /// Whether the device can recognize `language` (BCP 47: `de-DE`).
    async fn is_available(&self, language: String) -> bool;
    /// Asks for the microphone (and, on iOS, speech recognition) permission; `true` when granted.
    async fn request_permission(&self) -> Result<bool, RecognitionError>;
    /// Listens until `stop` (or until the platform hears the end of speech). The transcription so far
    /// goes to `transcript`; the result is the final text, empty when nothing was understood.
    async fn listen(&self, language: String, transcript: Arc<Transcript>) -> Result<String, RecognitionError>;
    /// Ends listening: the running `listen` completes with what was heard.
    async fn stop(&self);
}
