//! App logic of the Showcase example: a playground for built-in views. It records which button was
//! tapped last and what the scroll views reported, so UI tests can check taps, gestures and events.
use std::sync::Mutex;

uniffi::setup_scaffolding!();
// Localization (Locon): locales/*.json embedded; the UI reads its strings from here.
realnative_l10n::setup!(source = "en");

/// Everything the showcase screen displays, already formatted.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ShowcaseVm {
    pub status: String,
    pub page_info: String,
    pub inner_info: String,
    pub scroll_info: String,
    pub momentum_info: String,
    pub refresh_info: String,
    pub inset_info: String,
    pub edge_info: String,
    pub refreshing: bool,
}

/// Scroll metrics the paging view reports when it comes to rest.
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]
pub struct PagePos {
    pub x: f64,
    pub viewport_width: f64,
}

/// Offset of the inner scroll view.
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]
pub struct InnerPos {
    pub y: f64,
}

/// Offset and sizes of the page's main scroll view.
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]
pub struct MainPos {
    pub y: f64,
    pub content_height: f64,
    pub viewport_height: f64,
}

/// Offset and sizes of the scroll view with content insets (offset 0 = content start).
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]
pub struct InsetPos {
    pub y: f64,
    pub content_height: f64,
    pub viewport_height: f64,
}

/// Offset of a scroll view whose edge behaviour is checked (negative while pulled past the start).
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]
pub struct EdgePos {
    pub x: f64,
    pub y: f64,
}

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq)]
pub enum ShowcaseEvent {
    First,
    Last,
    Chip,
    PageSettled(PagePos),
    InnerDragBegan,
    InnerDragEnded(InnerPos),
    InnerMeasured(InnerPos),
    MainScrolled(MainPos),
    MomentumBegan,
    MomentumEnded,
    /// Pulled to refresh.
    Refresh,
    /// Shows the refresh indicator without a pull.
    StartRefresh,
    FinishRefresh,
    /// The scroll view with content insets moved or was measured.
    InsetScrolled(InsetPos),
    /// Scroll views with default edges, `bounces(false)`, and `always_bounce(true)` on fitting content.
    BounceScrolled(EdgePos),
    StiffScrolled(EdgePos),
    CenterScrolled(EdgePos),
}

#[derive(Default)]
struct State {
    last_tap: Option<&'static str>,
    page: u32,
    inner: &'static str,
    main: &'static str,
    momentum: &'static str,
    refreshes: u32,
    refreshing: bool,
    inset: Option<InsetPos>,
    /// Pulled past the start (offset below -1): default, `bounces(false)`, centred `always_bounce(true)`.
    bounced: bool,
    stiff_bounced: bool,
    center_bounced: bool,
    center_rest: Option<f64>,
}

#[derive(uniffi::Object, Default)]
pub struct Showcase {
    state: Mutex<State>,
}

#[uniffi::export]
impl Showcase {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn view(&self) -> ShowcaseVm {
        let s = self.state.lock().unwrap();
        ShowcaseVm {
            status: match s.last_tap {
                None => "Nothing tapped".into(),
                Some(t) => format!("Tapped: {t}"),
            },
            page_info: format!("Paging: page {}", s.page.max(1)),
            inner_info: format!(
                "Inner: {}",
                if s.inner.is_empty() { "idle" } else { s.inner }
            ),
            scroll_info: format!("Main: {}", if s.main.is_empty() { "top" } else { s.main }),
            momentum_info: format!(
                "Momentum: {}",
                if s.momentum.is_empty() {
                    "none"
                } else {
                    s.momentum
                }
            ),
            refresh_info: match (s.refreshes, s.refreshing) {
                (0, false) => "Refresh: idle".into(),
                (n, true) => format!("Refresh: {n} (refreshing)"),
                (n, false) => format!("Refresh: {n} (done)"),
            },
            refreshing: s.refreshing,
            inset_info: s.inset.map_or("Inset: idle".into(), inset),
            edge_info: format!(
                "Edges: bounce={} stiff={} center={}",
                yes(s.bounced),
                yes(s.stiff_bounced),
                yes(s.center_bounced)
            ),
        }
    }

    pub fn handle(&self, event: ShowcaseEvent) -> ShowcaseVm {
        {
            let mut s = self.state.lock().unwrap();
            match event {
                ShowcaseEvent::First => s.last_tap = Some("First"),
                ShowcaseEvent::Last => s.last_tap = Some("Last"),
                ShowcaseEvent::Chip => s.last_tap = Some("Chip"),
                ShowcaseEvent::PageSettled(p) => s.page = page(p),
                ShowcaseEvent::InnerDragBegan => s.inner = "dragging",
                ShowcaseEvent::InnerDragEnded(p) => {
                    s.inner = if p.y > 0.5 { "scrolled" } else { "at top" }
                }
                ShowcaseEvent::InnerMeasured(p) => {
                    if s.inner.is_empty() && p.y > 0.5 {
                        s.inner = "offset";
                    }
                }
                ShowcaseEvent::MainScrolled(p) => s.main = position(p),
                ShowcaseEvent::Refresh => {
                    s.refreshes += 1;
                    s.refreshing = true;
                }
                ShowcaseEvent::StartRefresh => s.refreshing = true,
                ShowcaseEvent::FinishRefresh => s.refreshing = false,
                ShowcaseEvent::InsetScrolled(p) => s.inset = Some(p),
                ShowcaseEvent::BounceScrolled(p) => s.bounced |= p.x < -1.0,
                ShowcaseEvent::StiffScrolled(p) => s.stiff_bounced |= p.x < -1.0,
                ShowcaseEvent::CenterScrolled(p) => {
                    // Centred content rests at a negative offset; a bounce moves it from there.
                    let rest = *s.center_rest.get_or_insert(p.x);
                    s.center_bounced |= (p.x - rest).abs() > 1.0;
                }
                ShowcaseEvent::MomentumBegan => s.momentum = "began",
                ShowcaseEvent::MomentumEnded => {
                    if s.momentum == "began" {
                        s.momentum = "began, ended";
                    }
                }
            }
        }
        self.view()
    }
}

/// 1-based page the paging view rests on.
fn page(p: PagePos) -> u32 {
    if p.viewport_width <= 0.0 {
        return 1;
    }
    (p.x / p.viewport_width).round() as u32 + 1
}

fn position(p: MainPos) -> &'static str {
    let max = (p.content_height - p.viewport_height).max(0.0);
    if p.y <= 1.0 {
        "top"
    } else if p.y >= max - 1.0 {
        "bottom"
    } else {
        "middle"
    }
}

fn yes(v: bool) -> &'static str {
    if v { "yes" } else { "no" }
}

/// `y=<offset>` while at the start or the content start; `end` at the bottom inset.
fn inset(p: InsetPos) -> String {
    // The farthest offset includes the bottom inset (40).
    let max = p.content_height + 40.0 - p.viewport_height;
    if p.y >= max - 1.0 {
        "Inset: end".into()
    } else {
        format!("Inset: y={}", p.y.round() as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_taps_and_scroll_events() {
        let s = Showcase::new();
        assert_eq!(s.view().status, "Nothing tapped");
        assert_eq!(s.handle(ShowcaseEvent::Last).status, "Tapped: Last");
        let settled = ShowcaseEvent::PageSettled(PagePos {
            x: 300.0,
            viewport_width: 300.0,
        });
        assert_eq!(s.handle(settled).page_info, "Paging: page 2");
        let end = MainPos {
            y: 500.0,
            content_height: 1000.0,
            viewport_height: 500.0,
        };
        assert_eq!(
            s.handle(ShowcaseEvent::MainScrolled(end)).scroll_info,
            "Main: bottom"
        );
        assert_eq!(
            s.handle(ShowcaseEvent::MomentumEnded).momentum_info,
            "Momentum: none"
        );
        s.handle(ShowcaseEvent::MomentumBegan);
        assert_eq!(
            s.handle(ShowcaseEvent::MomentumEnded).momentum_info,
            "Momentum: began, ended"
        );
    }
}

/// The layout lab: fixed texts only, so the iOS and Android layout-identity tests compare the same
/// boxes (cards, rows with a growing child, a column with a spacer).
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct LabVm {
    pub body: String,
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum LabEvent {
    Refresh,
}

#[derive(uniffi::Object, Default)]
pub struct Lab;

#[uniffi::export]
impl Lab {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self
    }

    pub fn view(&self) -> LabVm {
        LabVm { body: "Short body text".into() }
    }

    pub fn handle(&self, _event: LabEvent) -> LabVm {
        self.view()
    }
}
