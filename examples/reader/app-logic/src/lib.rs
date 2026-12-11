//! App logic of Reader: a trail guide (a PDF shipped with the app) shown by the `pdf` module's view.
//! The app moves it through its table of contents, searches it, zooms it, changes how its pages are
//! laid out, opens a password-protected copy, and draws its cover as a picture. What the user does in
//! the view (pages, zoom, taps, links) comes back as events.
use locon::t;
use pdf::{FitPolicy, PdfEvent, PdfOptions};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

uniffi::setup_scaffolding!();
// Localization (Locon): locales/*.json embedded; the UI reads its strings from here.
realnative_l10n::setup!(source = "en");
realnative_logic::setup!();

/// The id of the screen's `pdf_view`.
pub const VIEW: &str = "reader";

const GUIDE: &[u8] = include_bytes!("../samples/guide.pdf");
const LOCKED: &[u8] = include_bytes!("../samples/locked.pdf");

/// An entry of the table of contents.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct OutlineRow {
    pub id: String,
    pub title: String,
    pub page: u32,
}

/// Everything the screen shows.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ReaderVm {
    /// The file `pdf_view` shows.
    pub path: String,
    pub title: String,
    /// "Page 2 of 4 · 150 %".
    pub status: String,
    pub message: String,
    pub has_message: bool,
    pub outline: Vec<OutlineRow>,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub query: String,
    pub can_find: bool,
    /// "Match 1 of 2", empty before a search.
    pub matches: String,
    pub has_matches: bool,
    pub has_more_matches: bool,
    pub needs_password: bool,
    pub password: String,
    /// The layout's name, on the button that changes it.
    pub layout: String,
    /// A `file://` URL of the cover's picture.
    pub cover: String,
    pub has_cover: bool,
}

#[derive(uniffi::Enum, Clone, Debug)]
pub enum ReaderEvent {
    Appeared,
    OpenGuide,
    OpenLocked,
    PasswordChanged(String),
    Unlock,
    GoTo(u32),
    Previous,
    Next,
    Zoom(f64),
    QueryChanged(String),
    Find,
    NextMatch,
    ChangeLayout,
    MakeCover,
}

/// How the pages are laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Layout {
    /// Scrolled up and down.
    #[default]
    Scroll,
    /// One at a time, swiped.
    Pages,
    /// Side by side, scrolled left and right.
    Sideways,
}

#[derive(Default)]
struct State {
    locked: bool,
    title: String,
    pages: u32,
    page: u32,
    scale: f64,
    outline: Vec<OutlineRow>,
    message: String,
    query: String,
    matches: Option<usize>,
    current_match: usize,
    needs_password: bool,
    password: String,
    /// The password the view was given.
    given_password: Option<String>,
    layout: Layout,
    cover: String,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static LISTENING: AtomicBool = AtomicBool::new(false);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap();
    f(g.get_or_insert_with(|| State { scale: 1.0, ..State::default() }))
}

/// The guide (or its locked copy) as a file: written from the app's bytes on first use.
fn file(locked: bool) -> PathBuf {
    let base = storage::app_paths().map_or_else(|| std::env::temp_dir().join("reader-tests"), |p| PathBuf::from(p.data_dir()));
    let _ = std::fs::create_dir_all(&base);
    let (name, bytes) = if locked { ("locked.pdf", LOCKED) } else { ("guide.pdf", GUIDE) };
    let p = base.join(name);
    if std::fs::metadata(&p).map(|m| m.len() != bytes.len() as u64).unwrap_or(true) {
        let _ = std::fs::write(&p, bytes);
    }
    p
}

/// What the view is asked to show: the layout, and the password if one was given.
fn options(s: &State) -> PdfOptions {
    PdfOptions {
        password: s.given_password.clone(),
        paging: s.layout == Layout::Pages,
        horizontal: s.layout == Layout::Sideways,
        fit_policy: if s.layout == Layout::Scroll { FitPolicy::Width } else { FitPolicy::Both },
        max_scale: 4.0,
        ..PdfOptions::default()
    }
}

async fn send_options() {
    let o = with(|s| options(s));
    if let Some(p) = pdf::pdf() {
        let _ = p.set_options(VIEW.into(), o).await;
    }
}

/// What a view event changes, and the message to show (if any).
fn on_event(s: &mut State, e: PdfEvent) {
    match e {
        PdfEvent::Loaded { pages, title, outline, .. } => {
            s.pages = pages;
            s.needs_password = false;
            s.title = title;
            s.outline = outline
                .into_iter()
                .enumerate()
                .map(|(i, o)| OutlineRow { id: i.to_string(), title: format!("{}{}", "– ".repeat(o.level as usize), o.title), page: o.page })
                .collect();
            s.matches = None;
            s.message = t!("Opened {title}", title = s.title.clone());
        }
        PdfEvent::PageChanged { page, pages, .. } => {
            s.page = page;
            s.pages = pages;
        }
        PdfEvent::ScaleChanged { scale, .. } => s.scale = scale,
        PdfEvent::Tapped { page, x, y, .. } => {
            s.message = t!("Tapped page {page} at {x}, {y}", page = page.to_string(), x = format!("{x:.0}"), y = format!("{y:.0}"))
        }
        PdfEvent::LinkPressed { uri, .. } => s.message = t!("Link to {uri}", uri = uri),
        PdfEvent::PasswordRequired { wrong_password, .. } => {
            s.needs_password = true;
            s.title.clear();
            s.outline.clear();
            s.message = if wrong_password { t!("Wrong password") } else { t!("This document needs a password") };
        }
        PdfEvent::Failed { message, .. } => s.message = message,
    }
}

/// Reads the view's events for the whole app (once).
fn listen() {
    if LISTENING.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some(p) = pdf::pdf() else {
        LISTENING.store(false, Ordering::SeqCst);
        return;
    };
    realnative_logic::spawn(async move {
        while let Ok(e) = p.next_event().await {
            with(|s| on_event(s, e));
            realnative_logic::notify_ui();
        }
        LISTENING.store(false, Ordering::SeqCst);
    });
}

/// The size of a PNG from its header ("240 × 340").
fn png_size(path: &str) -> Option<(u32, u32)> {
    let b = std::fs::read(path).ok()?;
    (b.len() > 24 && &b[1..4] == b"PNG").then(|| (u32::from_be_bytes(b[16..20].try_into().unwrap()), u32::from_be_bytes(b[20..24].try_into().unwrap())))
}

fn layout_name(l: Layout) -> String {
    match l {
        Layout::Scroll => t!("Layout: scroll"),
        Layout::Pages => t!("Layout: pages"),
        Layout::Sideways => t!("Layout: side by side"),
    }
}

#[derive(uniffi::Object, Default)]
pub struct Reader;

#[uniffi::export]
impl Reader {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self
    }

    pub fn view(&self) -> ReaderVm {
        with(|s| ReaderVm {
            path: file(s.locked).to_string_lossy().to_string(),
            title: s.title.clone(),
            status: if s.pages == 0 {
                String::new()
            } else {
                t!("Page {page} of {pages} · {zoom} %", page = s.page.to_string(), pages = s.pages.to_string(), zoom = format!("{:.0}", s.scale * 100.0))
            },
            has_message: !s.message.is_empty(),
            message: s.message.clone(),
            outline: s.outline.clone(),
            can_go_back: s.page > 1,
            can_go_forward: s.page < s.pages,
            query: s.query.clone(),
            can_find: !s.query.trim().is_empty(),
            has_matches: s.matches.is_some(),
            matches: match s.matches {
                None => String::new(),
                Some(0) => t!("No matches"),
                Some(1) => t!("1 match"),
                Some(n) => t!("Match {current} of {count}", current = (s.current_match + 1).to_string(), count = n.to_string()),
            },
            has_more_matches: s.matches.is_some_and(|n| n > 1),
            needs_password: s.needs_password,
            password: s.password.clone(),
            layout: layout_name(s.layout),
            cover: s.cover.clone(),
            has_cover: !s.cover.is_empty(),
        })
    }

    pub async fn handle(&self, event: ReaderEvent) -> ReaderVm {
        let p = pdf::pdf();
        match event {
            ReaderEvent::Appeared => {
                listen();
                send_options().await;
            }
            ReaderEvent::OpenGuide | ReaderEvent::OpenLocked => {
                let locked = matches!(event, ReaderEvent::OpenLocked);
                with(|s| {
                    s.locked = locked;
                    s.given_password = None;
                    s.password.clear();
                    s.pages = 0;
                    s.title.clear();
                    s.outline.clear();
                });
                send_options().await;
            }
            ReaderEvent::PasswordChanged(text) => with(|s| s.password = text),
            ReaderEvent::Unlock => {
                with(|s| s.given_password = Some(s.password.clone()));
                send_options().await;
            }
            ReaderEvent::GoTo(page) => {
                if let Some(p) = p {
                    let _ = p.go_to_page(VIEW.into(), page, true).await;
                }
            }
            ReaderEvent::Previous | ReaderEvent::Next => {
                let to = with(|s| if matches!(event, ReaderEvent::Next) { (s.page + 1).min(s.pages) } else { s.page.saturating_sub(1).max(1) });
                if let Some(p) = p {
                    let _ = p.go_to_page(VIEW.into(), to, true).await;
                }
            }
            ReaderEvent::Zoom(scale) => {
                if let Some(p) = p {
                    let _ = p.set_scale(VIEW.into(), scale).await;
                }
            }
            ReaderEvent::QueryChanged(text) => with(|s| s.query = text),
            ReaderEvent::Find => {
                let q = with(|s| s.query.trim().to_string());
                if let Some(p) = p {
                    match p.search(VIEW.into(), q).await {
                        Ok(found) => with(|s| {
                            s.matches = Some(found.len());
                            s.current_match = 0;
                        }),
                        Err(e) => with(|s| s.message = e.to_string()),
                    }
                }
            }
            ReaderEvent::NextMatch => {
                let next = with(|s| {
                    let n = s.matches.unwrap_or(0).max(1);
                    s.current_match = (s.current_match + 1) % n;
                    s.current_match
                });
                if let Some(p) = p {
                    let _ = p.show_match(VIEW.into(), next as u32).await;
                }
            }
            ReaderEvent::ChangeLayout => {
                with(|s| {
                    s.layout = match s.layout {
                        Layout::Scroll => Layout::Pages,
                        Layout::Pages => Layout::Sideways,
                        Layout::Sideways => Layout::Scroll,
                    }
                });
                send_options().await;
            }
            ReaderEvent::MakeCover => {
                let path = file(false).to_string_lossy().to_string();
                let m = match pdf::thumbnail(&path, 1, 240).await {
                    Ok(png) => {
                        let (w, h) = png_size(&png).unwrap_or((0, 0));
                        with(|s| s.cover = format!("file://{png}"));
                        t!("Cover drawn: {w} × {h} px", w = w.to_string(), h = h.to_string())
                    }
                    Err(e) => e.to_string(),
                };
                with(|s| s.message = m);
            }
        }
        self.view()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf::OutlineItem;

    #[test]
    fn view_events_become_text() {
        let mut s = State { scale: 1.0, ..State::default() };
        on_event(
            &mut s,
            PdfEvent::Loaded {
                view: VIEW.into(),
                pages: 4,
                page_width: 420.0,
                page_height: 595.0,
                title: "Ridge Trail Guide".into(),
                outline: vec![OutlineItem { title: "The route".into(), page: 3, level: 0 }, OutlineItem { title: "Summit".into(), page: 3, level: 1 }],
            },
        );
        assert_eq!(s.outline[1].title, "– Summit");
        assert_eq!(s.message, "Opened Ridge Trail Guide");
        on_event(&mut s, PdfEvent::Tapped { view: VIEW.into(), page: 2, x: 40.4, y: 99.6 });
        assert_eq!(s.message, "Tapped page 2 at 40, 100");
        on_event(&mut s, PdfEvent::PasswordRequired { view: VIEW.into(), wrong_password: true });
        assert_eq!(s.message, "Wrong password");
        assert!(s.needs_password && s.outline.is_empty());
    }

    #[test]
    fn layouts_set_the_options() {
        let mut s = State::default();
        assert!(!options(&s).paging && options(&s).fit_policy == FitPolicy::Width);
        s.layout = Layout::Sideways;
        assert!(options(&s).horizontal && !options(&s).paging);
    }

    #[test]
    fn the_samples_are_written() {
        let p = file(false);
        assert_eq!(std::fs::read(&p).unwrap(), GUIDE);
        assert!(png_size(&p.to_string_lossy()).is_none());
    }
}
