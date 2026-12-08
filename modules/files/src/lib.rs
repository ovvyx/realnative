//! UI-scoped platform contract for files the user handles: picking documents
//! (`UIDocumentPickerViewController` / the Storage Access Framework's `ACTION_OPEN_DOCUMENT`), saving a
//! copy where the user chooses (the document picker's export / `ACTION_CREATE_DOCUMENT`), sharing text,
//! links and files (`UIActivityViewController` / `ACTION_SEND` through the system chooser) and opening a
//! file to view it or hand it to another app (Quick Look / `ACTION_VIEW`).
//!
//! The app's own files are plain `std::fs` in app logic, under the directories of the `storage` module
//! (`AppPaths`). Picked files arrive as copies in the app's cache, under their own names.
use realnative::rn;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FilesError {
    /// The file to save, share or open does not exist.
    #[error("no file at {path}")]
    NotFound { path: String },
    /// No app on the device opens this kind of file (`open`).
    #[error("no app opens this file")]
    NoApp,
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

impl From<uniffi::UnexpectedUniFFICallbackError> for FilesError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// What the document picker offers.
#[derive(Clone, Debug, PartialEq, Eq, Default, uniffi::Record)]
pub struct PickOptions {
    /// MIME types the user may pick: `"application/pdf"`, `"text/plain"`; a star after the slash
    /// takes a whole family (images, videos, audio, text). Empty: any file.
    pub types: Vec<String>,
    /// Several files at once.
    pub multiple: bool,
}

/// A picked document: a copy in the app's cache (the caller may move or delete it).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct PickedFile {
    pub path: String,
    /// The name the document had where the user picked it.
    pub name: String,
    pub size: u64,
    /// As the platform reports it; `None` when it does not know.
    pub mime_type: Option<String>,
}

/// What to share. At least one of `text`, `url`, `files`.
#[derive(Clone, Debug, PartialEq, Eq, Default, uniffi::Record)]
pub struct ShareContent {
    pub text: Option<String>,
    pub url: Option<String>,
    /// Paths of files to share (anywhere the app can read).
    pub files: Vec<String>,
    /// The subject when shared by email.
    pub subject: Option<String>,
    /// The title of the share sheet (Android's chooser).
    pub title: Option<String>,
}

/// How a share ended.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShareResult {
    /// The user picked a target (iOS: and the target finished; Android: the target was started).
    pub completed: bool,
    /// The target: an iOS activity type (`com.apple.UIKit.activity.Mail`) or an Android component
    /// (`com.google.android.gm/.ComposeActivityGmail`). `None` when dismissed.
    pub target: Option<String>,
}

#[rn::platform(scope = "ui")]
pub trait Files: Send + Sync {
    /// Shows the document picker (iCloud Drive, On My iPhone, Downloads, Google Drive, …). Empty when
    /// the user cancels.
    async fn pick(&self, options: PickOptions) -> Result<Vec<PickedFile>, FilesError>;
    /// Lets the user choose where to save a copy of the file at `path`, under `name`. `false` when the
    /// user cancels.
    async fn save(&self, path: String, name: String, mime_type: String) -> Result<bool, FilesError>;
    /// Shows the share sheet; completes when it closes.
    async fn share(&self, content: ShareContent) -> Result<ShareResult, FilesError>;
    /// Shows the file at `path`: Quick Look on iOS (with the system's "Open in…" and share options),
    /// on Android the app the user picks for its type. Completes when the user comes back. `NoApp`
    /// when nothing on the device shows it.
    async fn open_file(&self, path: String, mime_type: String) -> Result<(), FilesError>;
}

/// The MIME type of a file name by its extension (`"report.pdf"` → `"application/pdf"`);
/// `application/octet-stream` when unknown.
pub fn mime_type_of(name: &str) -> String {
    mime_guess::from_path(name).first_or_octet_stream().essence_str().to_string()
}

/// The adapter, or an error to show when no UI is up (logic running without a screen).
fn adapter() -> Result<std::sync::Arc<dyn Files>, FilesError> {
    files().ok_or(FilesError::Platform { detail: "no visible UI".into() })
}

fn existing(path: &str) -> Result<(), FilesError> {
    if std::path::Path::new(path).is_file() {
        Ok(())
    } else {
        Err(FilesError::NotFound { path: path.into() })
    }
}

/// Shows the document picker for one file of the given MIME types (empty: any); `None` when cancelled.
pub async fn pick_one(types: &[&str]) -> Result<Option<PickedFile>, FilesError> {
    let types = types.iter().map(|t| t.to_string()).collect();
    Ok(adapter()?.pick(PickOptions { types, multiple: false }).await?.into_iter().next())
}

/// Shows the document picker for several files of the given MIME types (empty: any).
pub async fn pick_many(types: &[&str]) -> Result<Vec<PickedFile>, FilesError> {
    let types = types.iter().map(|t| t.to_string()).collect();
    adapter()?.pick(PickOptions { types, multiple: true }).await
}

/// Saves a copy of the file at `path` where the user chooses, under its own name. `false`: cancelled.
pub async fn save(path: &str) -> Result<bool, FilesError> {
    existing(path)?;
    let name = std::path::Path::new(path).file_name().map_or("file".into(), |n| n.to_string_lossy().to_string());
    adapter()?.save(path.into(), name.clone(), mime_type_of(&name)).await
}

/// Shares text (and a link, if any).
pub async fn share_text(text: &str) -> Result<ShareResult, FilesError> {
    adapter()?.share(ShareContent { text: Some(text.into()), ..Default::default() }).await
}

/// Shares files.
pub async fn share_files(paths: &[&str]) -> Result<ShareResult, FilesError> {
    for p in paths {
        existing(p)?;
    }
    let files = paths.iter().map(|p| p.to_string()).collect();
    adapter()?.share(ShareContent { files, ..Default::default() }).await
}

/// Opens the file at `path` to view it or pass it to another app.
pub async fn open(path: &str) -> Result<(), FilesError> {
    existing(path)?;
    adapter()?.open_file(path.into(), mime_type_of(path)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_types() {
        assert_eq!(mime_type_of("a/report.pdf"), "application/pdf");
        assert_eq!(mime_type_of("notes.txt"), "text/plain");
        assert_eq!(mime_type_of("photo.JPG"), "image/jpeg");
        assert_eq!(mime_type_of("data"), "application/octet-stream");
    }

    #[test]
    fn missing_files_are_reported_before_the_ui() {
        let e = pollster::block_on(open("/no/such/file.pdf")).unwrap_err();
        assert!(matches!(e, FilesError::NotFound { .. }));
        let e = pollster::block_on(pick_one(&[])).unwrap_err();
        assert!(matches!(e, FilesError::Platform { .. }));
    }
}
