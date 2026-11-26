//! App logic of the Scan example: pick a photo, recognize its text on device, show the distinct
//! words. All decisions live here; the native adapters only show the picker and run OCR.
use photo_picker::PhotoPicker;
use std::sync::{Arc, Mutex};
use text_recognition::TextRecognizer;

uniffi::setup_scaffolding!();
// Localization (Locon): locales/*.json embedded; the UI reads its strings from here.
realnative_l10n::setup!(source = "en");

/// Everything the scan screen displays, already formatted.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ScanVm {
    /// Distinct recognized words, sorted, comma-separated.
    pub words: String,
    pub has_words: bool,
    /// Result of the last scan: word count, "nothing found", cancelled or an error.
    pub status: String,
    pub has_status: bool,
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum ScanEvent {
    PickPhoto,
    Clear,
}

#[derive(Debug, Clone, PartialEq)]
enum Outcome {
    Idle,
    Words(Vec<String>),
    NoText,
    Cancelled,
    Failed(String),
}

#[derive(uniffi::Object)]
pub struct Scan {
    outcome: Mutex<Outcome>,
}

impl Default for Scan {
    fn default() -> Self {
        Self {
            outcome: Mutex::new(Outcome::Idle),
        }
    }
}

#[uniffi::export]
impl Scan {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn view(&self) -> ScanVm {
        let outcome = self.outcome.lock().unwrap().clone();
        let (words, status) = match &outcome {
            Outcome::Idle => (vec![], String::new()),
            Outcome::Words(w) => (
                w.clone(),
                format!("{} word{}", w.len(), if w.len() == 1 { "" } else { "s" }),
            ),
            Outcome::NoText => (vec![], "No text found in this photo".into()),
            Outcome::Cancelled => (vec![], "No photo selected".into()),
            Outcome::Failed(e) => (vec![], format!("Scan failed: {e}")),
        };
        ScanVm {
            has_words: !words.is_empty(),
            words: words.join(", "),
            has_status: !status.is_empty(),
            status,
        }
    }

    pub async fn handle(&self, event: ScanEvent) -> ScanVm {
        let outcome = match event {
            ScanEvent::PickPhoto => {
                scan_photo(
                    photo_picker::photo_picker(),
                    text_recognition::text_recognizer(),
                )
                .await
            }
            ScanEvent::Clear => Outcome::Idle,
        };
        *self.outcome.lock().unwrap() = outcome;
        self.view()
    }
}

async fn scan_photo(
    picker: Option<Arc<dyn PhotoPicker>>,
    recognizer: Option<Arc<dyn TextRecognizer>>,
) -> Outcome {
    let (Some(picker), Some(recognizer)) = (picker, recognizer) else {
        return Outcome::Failed("photo picker or text recognizer is not installed".into());
    };
    let path = match picker.pick_image().await {
        Ok(Some(path)) => path,
        Ok(None) => return Outcome::Cancelled,
        Err(e) => return Outcome::Failed(e.to_string()),
    };
    let lines = recognizer.recognize(path.clone()).await;
    // The picked file is a temporary copy owned by the app.
    let _ = std::fs::remove_file(&path);
    match lines {
        Ok(lines) => match words(&lines) {
            w if w.is_empty() => Outcome::NoText,
            w => Outcome::Words(w),
        },
        Err(e) => Outcome::Failed(e.to_string()),
    }
}

/// Distinct lowercase words of at least two letters, sorted.
fn words(lines: &[String]) -> Vec<String> {
    let mut words: Vec<String> = lines
        .iter()
        .flat_map(|l| l.split_whitespace())
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .filter(|w| w.chars().count() > 1)
        .collect();
    words.sort();
    words.dedup();
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    use photo_picker::PhotoPickerError;
    use text_recognition::TextRecognitionError;

    struct FakePicker(Result<Option<String>, String>);
    #[async_trait::async_trait]
    impl PhotoPicker for FakePicker {
        async fn pick_image(&self) -> Result<Option<String>, PhotoPickerError> {
            self.0
                .clone()
                .map_err(|detail| PhotoPickerError::Platform { detail })
        }
    }

    struct FakeOcr(Vec<&'static str>);
    #[async_trait::async_trait]
    impl TextRecognizer for FakeOcr {
        async fn recognize(&self, _path: String) -> Result<Vec<String>, TextRecognitionError> {
            Ok(self.0.iter().map(|s| s.to_string()).collect())
        }
    }

    fn run(picker: FakePicker, ocr: FakeOcr) -> Outcome {
        pollster::block_on(scan_photo(Some(Arc::new(picker)), Some(Arc::new(ocr))))
    }

    #[test]
    fn picked_photo_becomes_sorted_distinct_words() {
        let out = run(
            FakePicker(Ok(Some("/tmp/x".into()))),
            FakeOcr(vec!["Hello, Rust!", "hello world a"]),
        );
        assert_eq!(out, Outcome::Words(vec!["hello".into(), "rust".into(), "world".into()]));
    }

    #[test]
    fn cancel_empty_and_errors() {
        assert_eq!(run(FakePicker(Ok(None)), FakeOcr(vec![])), Outcome::Cancelled);
        assert_eq!(
            run(FakePicker(Ok(Some("/tmp/x".into()))), FakeOcr(vec!["!"])),
            Outcome::NoText
        );
        assert!(matches!(
            run(FakePicker(Err("denied".into())), FakeOcr(vec![])),
            Outcome::Failed(e) if e.contains("denied")
        ));
        assert!(matches!(
            pollster::block_on(scan_photo(None, None)),
            Outcome::Failed(_)
        ));
    }

    #[test]
    fn view_model_texts() {
        let scan = Scan::new();
        assert!(!scan.view().has_status);
        *scan.outcome.lock().unwrap() = Outcome::Words(vec!["hello".into(), "rust".into()]);
        let vm = scan.view();
        assert_eq!((vm.words.as_str(), vm.status.as_str()), ("hello, rust", "2 words"));
        assert!(pollster::block_on(scan.handle(ScanEvent::Clear)) == Scan::new().view());
    }
}
