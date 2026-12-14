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

/// The card deck demo (`card_deck` screen, `cards` module): countries to swipe through, each with
/// its capital on the back. Swiped right: known; left: again.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct DeckVm {
    /// The top card (`key` changes with each card).
    pub key: String,
    pub front: String,
    pub back: String,
    pub flipped: bool,
    /// The card under it, shown while the top one flies off.
    pub next: String,
    pub has_next: bool,
    /// "Known 1 · Again 2".
    pub summary: String,
    /// The swipe hint until the first answer.
    pub hint: bool,
    pub done: bool,
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum DeckEvent {
    Flip,
    Known,
    Again,
    Released,
    Restart,
}

const DECK: &[(&str, &str)] = &[
    ("France", "Paris"),
    ("Japan", "Tokyo"),
    ("Kenya", "Nairobi"),
    ("Peru", "Lima"),
    ("Canada", "Ottawa"),
];

#[derive(Default)]
struct DeckState {
    index: usize,
    flipped: bool,
    known: u32,
    again: u32,
    answered: bool,
}

#[derive(uniffi::Object, Default)]
pub struct Deck {
    state: Mutex<DeckState>,
}

#[uniffi::export]
impl Deck {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn view(&self) -> DeckVm {
        let s = self.state.lock().unwrap();
        let card = DECK.get(s.index);
        let next = DECK.get(s.index + 1);
        DeckVm {
            key: s.index.to_string(),
            front: card.map(|c| c.0).unwrap_or_default().into(),
            back: card.map(|c| c.1).unwrap_or_default().into(),
            flipped: s.flipped,
            next: next.map(|c| c.0).unwrap_or_default().into(),
            has_next: next.is_some(),
            summary: format!("Known {} · Again {}", s.known, s.again),
            hint: !s.answered,
            done: card.is_none(),
        }
    }

    pub fn handle(&self, event: DeckEvent) -> DeckVm {
        {
            let mut s = self.state.lock().unwrap();
            match event {
                DeckEvent::Flip => s.flipped = !s.flipped,
                DeckEvent::Released => s.answered = true,
                DeckEvent::Known | DeckEvent::Again if s.index < DECK.len() => {
                    if matches!(event, DeckEvent::Known) {
                        s.known += 1;
                    } else {
                        s.again += 1;
                    }
                    s.answered = true;
                    s.index += 1;
                    s.flipped = false;
                }
                DeckEvent::Known | DeckEvent::Again => {}
                DeckEvent::Restart => *s = DeckState { answered: true, ..Default::default() },
            }
        }
        self.view()
    }
}

#[cfg(test)]
mod deck_tests {
    use super::*;

    #[test]
    fn answers_move_through_the_deck() {
        let d = Deck::new();
        assert!(d.view().hint);
        assert!(d.handle(DeckEvent::Flip).flipped);
        let v = d.handle(DeckEvent::Known);
        assert_eq!((v.front.as_str(), v.flipped, v.hint), ("Japan", false, false));
        for _ in 0..4 {
            d.handle(DeckEvent::Again);
        }
        let v = d.handle(DeckEvent::Known);
        assert!(v.done);
        assert_eq!(v.summary, "Known 1 · Again 4");
        assert_eq!(d.handle(DeckEvent::Restart).front, "France");
    }
}

/// The form controls demo (`form_demo` screen, `forms` module): settings that each control shows and
/// changes, with a summary line of what the logic holds.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct FormsVm {
    pub notify: bool,
    /// Only while `notify` is on.
    pub digest: bool,
    pub terms: bool,
    pub sizes: Vec<String>,
    pub size: String,
    pub units: Vec<String>,
    pub unit: String,
    pub countries: Vec<String>,
    /// Empty until one is chosen.
    pub country: String,
    /// "notify on · digest off · terms off · Medium · Metric · none".
    pub summary: String,
}

#[derive(uniffi::Enum, Clone, Debug)]
pub enum FormsEvent {
    Notify(bool),
    Digest(bool),
    Terms(bool),
    Size(String),
    Unit(String),
    Country(String),
}

const SIZES: [&str; 3] = ["Small", "Medium", "Large"];
const UNITS: [&str; 2] = ["Metric", "Imperial"];
const COUNTRIES: [&str; 4] = ["Canada", "Japan", "Kenya", "Peru"];

struct FormsState {
    notify: bool,
    digest: bool,
    terms: bool,
    size: String,
    unit: String,
    country: String,
}

#[derive(uniffi::Object)]
pub struct Forms {
    state: Mutex<FormsState>,
}

#[uniffi::export]
impl Forms {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self {
            state: Mutex::new(FormsState {
                notify: true,
                digest: false,
                terms: false,
                size: "Medium".into(),
                unit: "Metric".into(),
                country: String::new(),
            }),
        }
    }

    pub fn view(&self) -> FormsVm {
        let s = self.state.lock().unwrap();
        let on = |b: bool| if b { "on" } else { "off" };
        let list = |l: &[&str]| l.iter().map(|x| x.to_string()).collect();
        FormsVm {
            notify: s.notify,
            digest: s.digest,
            terms: s.terms,
            sizes: list(&SIZES),
            size: s.size.clone(),
            units: list(&UNITS),
            unit: s.unit.clone(),
            countries: list(&COUNTRIES),
            country: s.country.clone(),
            summary: format!(
                "notify {} · digest {} · terms {} · {} · {} · {}",
                on(s.notify),
                on(s.digest),
                on(s.terms),
                s.size,
                s.unit,
                if s.country.is_empty() { "none" } else { &s.country }
            ),
        }
    }

    pub fn handle(&self, event: FormsEvent) -> FormsVm {
        {
            let mut s = self.state.lock().unwrap();
            match event {
                FormsEvent::Notify(v) => {
                    s.notify = v;
                    if !v {
                        s.digest = false;
                    }
                }
                // The control is disabled while notifications are off; the logic holds the rule too.
                FormsEvent::Digest(v) => s.digest = v && s.notify,
                FormsEvent::Terms(v) => s.terms = v,
                FormsEvent::Size(v) if SIZES.contains(&v.as_str()) => s.size = v,
                FormsEvent::Unit(v) if UNITS.contains(&v.as_str()) => s.unit = v,
                FormsEvent::Country(v) if COUNTRIES.contains(&v.as_str()) => s.country = v,
                FormsEvent::Size(_) | FormsEvent::Unit(_) | FormsEvent::Country(_) => {}
            }
        }
        self.view()
    }
}

#[cfg(test)]
mod forms_tests {
    use super::*;

    #[test]
    fn controls_change_the_settings() {
        let f = Forms::new();
        assert_eq!(f.view().summary, "notify on · digest off · terms off · Medium · Metric · none");
        assert!(f.handle(FormsEvent::Digest(true)).digest);
        let v = f.handle(FormsEvent::Notify(false));
        assert!(!v.notify && !v.digest);
        assert!(!f.handle(FormsEvent::Digest(true)).digest, "digest needs notifications");
        assert_eq!(f.handle(FormsEvent::Size("Huge".into())).size, "Medium");
        let v = f.handle(FormsEvent::Country("Peru".into()));
        assert_eq!(v.summary, "notify off · digest off · terms off · Medium · Metric · Peru");
    }
}
