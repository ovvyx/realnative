//! PDF documents: [`pdf_view`] shows one (PDFKit's `PDFView` on iOS, pages drawn by PDFium in Compose on
//! Android). App logic sets how it shows ([`PdfOptions`]), moves it to a page, zooms and searches it
//! ([`Pdf`]); its loading, page changes, zoom, taps and links come back as [`PdfEvent`]s.
//! [`Pdf::render_page`] draws a page into a PNG (thumbnails, previews) without a view.
use realnative::prelude::*;
use realnative::rn;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum PdfError {
    /// No file at `path`.
    #[error("no file at {path}")]
    NotFound { path: String },
    /// The document is protected and no password, or a wrong one, was given.
    #[error("the document needs a password")]
    PasswordRequired,
    /// Not a PDF, or a damaged one.
    #[error("not a readable PDF: {detail}")]
    Invalid { detail: String },
    /// The view is not on screen, or the platform failed.
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

// Unexpected errors thrown by an adapter arrive as this variant.
impl From<uniffi::UnexpectedUniFFICallbackError> for PdfError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// How a page fits the view at scale 1.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FitPolicy {
    /// The page's width fills the view's width.
    Width,
    /// The page's height fills the view's height.
    Height,
    /// The whole page is visible: width or height, whichever fits.
    #[default]
    Both,
}

/// How a `pdf_view` shows its document. Changing options keeps the page the user is on.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct PdfOptions {
    /// For a protected document; a wrong one gives [`PdfEvent::PasswordRequired`] with `wrong_password`.
    pub password: Option<String>,
    /// The page shown first (from 1).
    pub page: u32,
    /// The zoom: 1 is the page fitted as `fit_policy` says, 2 twice that.
    pub scale: f64,
    pub min_scale: f64,
    pub max_scale: f64,
    pub fit_policy: FitPolicy,
    /// Pages side by side, scrolled left and right.
    pub horizontal: bool,
    /// One page at a time, swiped like a book.
    pub paging: bool,
    /// With `horizontal`: the first page on the right (Arabic, Hebrew, manga).
    pub right_to_left: bool,
    /// Only the first page, without scrolling (a cover, a preview).
    pub single_page: bool,
    /// Space between pages, in points (= dp).
    pub spacing: f64,
    pub shows_horizontal_scroll_indicator: bool,
    pub shows_vertical_scroll_indicator: bool,
    /// A double tap zooms in (to twice the fit, then the maximum) and back out.
    pub double_tap_zoom: bool,
    /// Draws the document's annotations (comments, highlights, form fields).
    pub render_annotations: bool,
    /// Smooth edges of text and lines.
    pub antialiasing: bool,
    /// A spinner while the document opens.
    pub shows_activity_indicator: bool,
    /// Around and between the pages (0xAARRGGBB); `None`: the platform's gray.
    pub background: Option<u32>,
}

impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            password: None,
            page: 1,
            scale: 1.0,
            min_scale: 1.0,
            max_scale: 3.0,
            fit_policy: FitPolicy::Both,
            horizontal: false,
            paging: false,
            right_to_left: false,
            single_page: false,
            spacing: 10.0,
            shows_horizontal_scroll_indicator: true,
            shows_vertical_scroll_indicator: true,
            double_tap_zoom: true,
            render_annotations: true,
            antialiasing: true,
            shows_activity_indicator: true,
            background: None,
        }
    }
}

/// An entry of a document's table of contents, in order; `level` 0 for the top entries, 1 for those
/// under the one before, and so on.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct OutlineItem {
    pub title: String,
    /// From 1.
    pub page: u32,
    pub level: u32,
}

/// A place where a search found its text.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct SearchMatch {
    /// From 1.
    pub page: u32,
}

/// What happened in a `pdf_view` (`view` is the `id` given to it).
#[derive(uniffi::Enum, Clone, Debug, PartialEq)]
pub enum PdfEvent {
    /// The document opened. `page_width` / `page_height`: the first page's size in points (1/72 inch).
    Loaded { view: String, pages: u32, page_width: f64, page_height: f64, title: String, outline: Vec<OutlineItem> },
    /// The page mostly visible changed (from 1).
    PageChanged { view: String, page: u32, pages: u32 },
    /// The user (or the app) zoomed; 1 is the page fitted.
    ScaleChanged { view: String, scale: f64 },
    /// A tap on page `page` at `x`, `y`: points from the page's top-left corner.
    Tapped { view: String, page: u32, x: f64, y: f64 },
    /// A link to outside the document was tapped (the app decides what to open). Links to its own pages
    /// move the view there by themselves.
    LinkPressed { view: String, uri: String },
    /// The document is protected: set [`PdfOptions::password`]. `wrong_password`: the one given did not
    /// open it.
    PasswordRequired { view: String, wrong_password: bool },
    /// The file is missing or not a PDF.
    Failed { view: String, message: String },
}

/// UI-scoped: the views are on screen. Options and moves for a view not shown yet wait for it.
#[rn::platform(scope = "ui")]
pub trait Pdf: Send + Sync {
    /// Waits for the next event of any view. Call it in a loop while PDF views are shown.
    async fn next_event(&self) -> Result<PdfEvent, PdfError>;
    /// How view `view` shows its document ([`PdfOptions::default`] until set).
    async fn set_options(&self, view: String, options: PdfOptions) -> Result<(), PdfError>;
    /// Shows page `page` (from 1) of view `view`.
    async fn go_to_page(&self, view: String, page: u32, animated: bool) -> Result<(), PdfError>;
    /// Zooms view `view` (1: the page fitted), within its options' limits.
    async fn set_scale(&self, view: String, scale: f64) -> Result<(), PdfError>;
    /// Finds `text` in view `view`'s document (ignoring case), highlights every match and shows the
    /// first. Empty `text` clears the highlights.
    async fn search(&self, view: String, text: String) -> Result<Vec<SearchMatch>, PdfError>;
    /// Shows match `index` (from 0) of the last search, marked as the current one.
    async fn show_match(&self, view: String, index: u32) -> Result<(), PdfError>;
    /// Draws page `page` (from 1) of the PDF at `path`, `width` pixels wide, into a PNG in the app's
    /// cache; returns its path (the caller may delete it).
    async fn render_page(&self, path: String, page: u32, width: u32, password: Option<String>) -> Result<String, PdfError>;
}

/// The PDF at `path` (a file the app can read), shown as [`PdfOptions`] of view `id` say: pages
/// scrolled, zoomed with two fingers, links followed. `id` names it for [`Pdf::set_options`],
/// [`Pdf::go_to_page`] and its [`PdfEvent`]s. A new `path` opens that document. Takes the whole size
/// offered.
#[rn::native_view]
pub fn pdf_view(id: Str, path: Str) -> View;

/// The adapter, or an error to show when no UI is up (logic running without a screen).
fn adapter() -> Result<std::sync::Arc<dyn Pdf>, PdfError> {
    pdf().ok_or(PdfError::Platform { detail: "no visible UI".into() })
}

/// A thumbnail of page `page` (from 1) of the PDF at `path`, `width` pixels wide: the path of a PNG in
/// the app's cache.
pub async fn thumbnail(path: &str, page: u32, width: u32) -> Result<String, PdfError> {
    if !std::path::Path::new(path).is_file() {
        return Err(PdfError::NotFound { path: path.into() });
    }
    adapter()?.render_page(path.into(), page, width, None).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults() {
        let o = PdfOptions::default();
        assert_eq!((o.page, o.scale, o.min_scale, o.max_scale, o.spacing), (1, 1.0, 1.0, 3.0, 10.0));
        assert_eq!(o.fit_policy, FitPolicy::Both);
        assert!(o.double_tap_zoom && o.render_annotations && !o.paging && !o.horizontal);
    }

    #[test]
    fn missing_files_are_reported_before_the_ui() {
        let e = pollster::block_on(thumbnail("/no/such/file.pdf", 1, 100)).unwrap_err();
        assert!(matches!(e, PdfError::NotFound { .. }));
    }
}
