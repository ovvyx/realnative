//! The RealNative UI subset: parse and validate `#[rn::screen]` and `#[rn::component]` functions
//! into a small IR.
//!
//! Shared by the attribute macros (diagnostics in the IDE during `cargo check`) and by
//! `realnative generate` (code generation), so both report exactly the same errors.

use proc_macro2::Span;

mod theme;
use syn::spanned::Spanned;
use syn::{BinOp, Expr, ExprMacro, FnArg, ItemFn, Lit, Pat, Stmt, UnOp};
pub use theme::{
    COLOR_ROLES, FontSpec, StyleFn, TEXT_ROLES, TOKEN_BASE, Theme, Token, WEIGHTS, parse_style,
    scan_theme, set_theme, weight_value,
};

#[derive(Debug, Clone)]
pub struct Screen {
    pub name: String,
    pub logic: String,
    pub vm_type: String,
    pub event_type: String,
    pub states: Vec<StateDecl>,
    /// `let x = ui.scroll_ref();`: handles for scroll view methods (`x.scroll_to_end(true)`).
    pub scroll_refs: Vec<String>,
    /// `ui.title(..);`: the navigation bar title.
    pub title: Option<StrExpr>,
    /// `ui.hide_tab_bar();`: the screen covers the tab bar while it is shown.
    pub hides_tab_bar: bool,
    /// `ui.disable_back_swipe();`: iOS swipe-back gestures are off on this screen.
    pub no_back_swipe: bool,
    /// `ui.background_image("name");`: `assets/images/<name>.png` under the whole screen.
    pub background_image: Option<(String, Span)>,
    /// `ui.background_color(color);`: the screen's color under the whole screen (system bars too).
    pub background_color: Option<u32>,
    /// `ui.header_right(view);`: a control at the trailing end of the navigation bar.
    pub header_right: Option<Node>,
    /// `ui.alert(..);` statements.
    pub alerts: Vec<Alert>,
    /// `ui.on_appear(handler);`: runs each time the screen is shown (first time and when it is
    /// visible again: back navigation, tab switch, the sheet over it closed).
    pub on_appear: Option<Handler>,
    /// `ui.on_disappear(handler);`: runs each time the screen stops being visible (another screen
    /// pushed over it, another tab, a sheet presented over it, closed).
    pub on_disappear: Option<Handler>,
    pub body: Node,
}

impl Screen {
    /// Every `ui.confirm(..)` of the screen (each gets its own dialog state).
    pub fn confirms(&self) -> Vec<Confirm> {
        let mut out = vec![];
        for h in handlers(&self.body) {
            if let Handler::Confirm(c) = h {
                out.push(*c);
            }
        }
        out.sort_by_key(|c| c.id);
        out.dedup_by_key(|c| c.id);
        out
    }
}

/// `#[rn::app] pub fn app() -> App { .. }`: how the screens are arranged at the root.
#[derive(Debug, Clone)]
pub enum AppRoot {
    /// `stack(screen)`: one navigation stack starting at `screen`.
    Stack(String),
    /// `tabs![tab(screen, title), ..]`: a tab bar; every tab has its own navigation stack.
    Tabs(Vec<Tab>),
}

/// `.link("projects/{id}", screen)` on the app root: a deep link path (after the scheme / host) that
/// opens `screen`; `{name}` segments fill the screen's route parameters of that name.
#[derive(Debug, Clone)]
pub struct Link {
    pub pattern: String,
    pub segments: Vec<LinkSeg>,
    pub screen: String,
    pub span: Span,
}

/// A number read at runtime: an `f64` field of the vm or a row, or an `f64` component parameter.
#[derive(Debug, Clone, PartialEq)]
pub enum NumRef {
    Field(Vec<String>),
    Param(String),
}

/// Text shaping.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextOpts {
    /// At most this many lines, the last one ends with "…".
    pub max_lines: Option<u32>,
    pub uppercase: bool,
    /// Extra space between characters in points.
    pub letter_spacing: Option<f64>,
    /// `**bold**` and `*italic*` in the text are styled.
    pub markdown: bool,
    /// `.text_align(TextAlign::Center)`: lines aligned in the text's box.
    pub align: Option<TextAlign>,
    /// A line under / through the text.
    pub underline: bool,
    pub strikethrough: bool,
    /// `adjusts_font_size_to_fit()`: the font gets smaller (down to `minimum_font_scale`, else 0.1 of
    /// it) until the text fits its lines and width.
    pub fit: bool,
    pub min_font_scale: Option<f64>,
}

/// How the lines of a text line up in its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Leading,
    Center,
    Trailing,
}

/// What `#[rn::app]` declares: the root, its deep links and the gate.
pub type AppDef = (AppRoot, Vec<Link>, Option<Gate>);

/// `.gate(app_logic::signed_in, sign_in)` on the app root (react-navigation "authentication flow"):
/// while the app-logic function `check` returns `false`, the app shows a stack starting at `screen`
/// instead of the root. Read at start, after every event and after `notify_ui()`.
#[derive(Debug, Clone)]
pub struct Gate {
    /// An exported app-logic function `fn() -> bool`.
    pub check: String,
    pub screen: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LinkSeg {
    Lit(String),
    Param(String),
}

impl Link {
    pub fn params(&self) -> Vec<&str> {
        self.segments
            .iter()
            .filter_map(|s| match s {
                LinkSeg::Param(p) => Some(p.as_str()),
                LinkSeg::Lit(_) => None,
            })
            .collect()
    }
}

fn parse_link_pattern(lit: &syn::LitStr) -> syn::Result<Vec<LinkSeg>> {
    let v = lit.value();
    if v.starts_with('/') || v.ends_with('/') || v.contains("//") || v.contains('?') {
        return err(
            lit,
            "a link pattern is a path without leading or trailing `/` or a query: `projects/{id}`",
        );
    }
    if v.is_empty() {
        return Ok(vec![]);
    }
    v.split('/')
        .map(|seg| {
            if let Some(name) = seg.strip_prefix('{').and_then(|x| x.strip_suffix('}')) {
                if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return err(lit, format!("bad parameter `{seg}` in the link pattern"));
                }
                Ok(LinkSeg::Param(name.to_string()))
            } else if seg.contains(['{', '}']) {
                err(
                    lit,
                    format!("a segment is either text or a whole `{{param}}`: `{seg}`"),
                )
            } else {
                Ok(LinkSeg::Lit(seg.to_string()))
            }
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct Tab {
    pub screen: String,
    pub title: StrExpr,
    /// `.icon("name")`: an asset image (`assets/images/<name>.png`), drawn as a template.
    pub icon: Option<String>,
    /// `tabs![..].show_labels(false)`: icons only; the title stays the accessibility label.
    pub show_label: bool,
    pub span: Span,
}

/// `#[rn::component] pub fn name(params..) -> View { .. }`: reusable UI written in Rust.
#[derive(Debug, Clone)]
pub struct Component {
    pub name: String,
    pub params: Vec<Param>,
    pub body: Node,
    /// `#[rn::native_view]`: no body; the app draws it in Swift and Kotlin (`<Name>View`).
    pub native: bool,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub kind: ParamKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    Str,
    Bool,
    Num,
    Handler,
    /// Native views only: a theme color, a list of them, a view built in the DSL (a slot).
    Color,
    Colors,
    View,
    /// Native views only: a handler given the value the view reports (`BoolHandler`,
    /// `TextHandler`, `NumHandler`).
    ValueHandler(ValueType),
    /// Native views only: texts from the view model (`&[String]`: options of a picker).
    Strs,
}

/// What a native view reports to a value handler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    Bool,
    Text,
    Num,
}

impl ValueType {
    /// The Rust type of the event's payload.
    pub fn rust(self) -> &'static str {
        match self {
            ValueType::Bool => "bool",
            ValueType::Text => "String",
            ValueType::Num => "f64",
        }
    }
}

#[derive(Debug, Clone)]
pub struct StateDecl {
    pub name: String,
    pub init: Literal,
}

#[derive(Debug, Clone)]
pub enum Literal {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Justify {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
    Baseline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextStyle {
    Title,
    Headline,
    Body,
    Caption,
    Button,
}

/// Where snap points sit relative to the viewport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SnapAlign {
    Start,
    Center,
    End,
}

/// Snap points of a scroll view.
#[derive(Debug, Clone, PartialEq)]
pub enum SnapPoints {
    Interval(f64),
    Offsets(Vec<f64>),
}

/// Normal / fast deceleration (UIScrollView rates).
pub const DECELERATION_NORMAL: f64 = 0.998;
pub const DECELERATION_FAST: f64 = 0.99;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HitShape {
    Rect,
    Circle,
    Capsule,
    RoundedRect(f64),
}

/// Touch behavior of `button` / `pressable`.
#[derive(Debug, Clone)]
pub struct Press {
    pub enabled: Option<BoolExpr>,
    pub on_press: Option<Handler>,
    /// `.on_long_press(handler)`: held for 0.5 s; the press handler does not run then.
    pub on_long_press: Option<Handler>,
    pub hit_slop: f64,
    pub hit_shape: HitShape,
    pub pressed_opacity: Option<f64>,
}

impl Default for Press {
    fn default() -> Self {
        Press {
            enabled: None,
            on_press: None,
            on_long_press: None,
            hit_slop: 0.0,
            hit_shape: HitShape::Rect,
            pressed_opacity: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Column,
    Row,
}

/// Modifiers valid on every view. Box model: size includes padding; background fills the padded box.
#[derive(Debug, Clone, Default)]
pub struct Mods {
    pub flex: Option<f64>,
    /// `flex_shrink(n)`: a share of an overflowing line given up.
    pub flex_shrink: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub padding_h: f64,
    pub padding_v: f64,
    pub background: Option<u32>,
    pub corner_radius: Option<f64>,
    /// `.absolute_fill()` on a `zstack!` child: the whole box of the stack, without sizing it.
    pub absolute_fill: bool,
    /// `.key(&vm.card.id)`: the view's identity; a new key is a new view (its own state, gestures and
    /// animations start fresh).
    pub key: Option<StrExpr>,
    /// `.align_self(Align::Stretch)`: this view's alignment in its flex container.
    pub align_self: Option<Align>,
    /// `.corner_radii(top_left, top_right, bottom_right, bottom_left)`.
    pub corner_radii: Option<[f64; 4]>,
    pub a11y_label: Option<StrExpr>,
    pub a11y_hidden: bool,
    /// `.test_id(..)`: what UI tests find the view by (iOS accessibility identifier, Android test tag).
    pub test_id: Option<StrExpr>,
    /// Space outside the box (and its background), counted by the layout.
    pub margin_h: f64,
    pub margin_v: f64,
    pub min_width: Option<f64>,
    pub max_width: Option<f64>,
    pub min_height: Option<f64>,
    pub max_height: Option<f64>,
    /// width / height.
    pub aspect_ratio: Option<f64>,
    /// width, color, drawn inside the box.
    pub border: Option<(f64, u32)>,
    /// Clip the content to the box and its corner radius.
    pub clip: bool,
    /// 0.0 ..= 1.0.
    pub opacity: Option<f64>,
    pub shadow: Option<Shadow>,
    /// Linear gradient background: from, to, horizontal (else top → bottom).
    pub gradient: Option<(u32, u32, bool)>,
    /// Visual offset; the layout keeps the original place.
    pub offset: Option<(f64, f64)>,
    /// Static transforms, degrees for rotation.
    pub scale: Option<f64>,
    pub rotate: Option<f64>,
    /// `.scale_when(cond, ..)` etc.: effects while `cond` holds.
    pub effects: Vec<(BoolExpr, Effect)>,
    /// `.pulse_when(cond, scale, half_period_ms)`.
    pub pulse: Option<(BoolExpr, f64, f64)>,
    /// `.pulse_opacity_when(cond, opacity, half_period_ms)`.
    pub pulse_opacity: Option<(BoolExpr, f64, f64)>,
    /// `.animation(..)`: how the `*_when` effects move.
    pub anim: Option<Anim>,
    /// `.animate_size(..)`: size changes of the box animate.
    pub animate_size: Option<Anim>,
    /// `.on_double_tap(handler)`.
    pub double_tap: Option<Handler>,
    /// `.on_swipe(Swipe::Left, handler)`: a quick drag in that direction.
    pub swipes: Vec<(Swipe, Handler)>,
    /// `.enabled(cond)` on a view other than a button: the controls inside (native views) take no
    /// input while it is false, and look disabled.
    pub enabled: Option<BoolExpr>,
    /// `.tint(color)` on a view other than an image, a progress bar or a spinner: the accent color
    /// of the controls inside (native views: a switch's track, a checkbox, a picker).
    pub tint: Option<u32>,
}

/// A swipe direction (`Swipe::Left` = the finger moves to the left).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Swipe {
    Left,
    Right,
    Up,
    Down,
}

/// How a change moves (ADR-0008): explicit curves and springs, the same on both platforms.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Anim {
    Linear(f64),
    EaseIn(f64),
    EaseOut(f64),
    EaseInOut(f64),
    /// response (seconds, the period of the undamped oscillation), damping fraction (1 = no bounce).
    Spring {
        response: f64,
        damping: f64,
    },
}

/// How a `show_if(..)` view enters and leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Transition {
    #[default]
    Fade,
    Scale,
    SlideTop,
    SlideBottom,
    SlideLeading,
    SlideTrailing,
}

/// A transform or opacity that applies while a condition holds (animated with `Mods::anim`).
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Scale(f64),
    Rotate(f64),
    Opacity(f64),
    Offset(f64, f64),
}

/// Color, opacity, blur radius and offset of a shadow drawn under the box shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub color: u32,
    pub opacity: f64,
    pub radius: f64,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone)]
pub enum Node {
    Flex {
        direction: Direction,
        gap: f64,
        justify: Justify,
        /// `None` = default: stretch in columns, start in rows.
        align: Option<Align>,
        wrap: bool,
        children: Vec<Node>,
        mods: Mods,
    },
    Overlay {
        children: Vec<Node>,
        mods: Mods,
    },
    Text {
        text: StrExpr,
        style: TextStyle,
        /// `.font(theme::X)`: a theme font instead of a built-in style.
        font: Option<FontSpec>,
        color: Option<u32>,
        heading: bool,
        opts: TextOpts,
        mods: Mods,
    },
    Button {
        label: StrExpr,
        press: Press,
        mods: Mods,
    },
    Pressable {
        child: Box<Node>,
        press: Press,
        mods: Mods,
    },
    /// Scroll view around one child: vertical, or horizontal with `.horizontal()`.
    Scroll {
        child: Box<Node>,
        props: Box<ScrollProps>,
        mods: Mods,
    },
    /// `modal(cond, view, on_dismiss)`: `view` over the whole screen (tab bar included) while
    /// `cond` holds; it draws its own backdrop. The system back gesture / button runs `on_dismiss`.
    Modal {
        cond: BoolExpr,
        child: Box<Node>,
        on_dismiss: Handler,
    },
    /// `show_if(cond, view)`: the view enters and leaves with a transition.
    Visible {
        cond: BoolExpr,
        child: Box<Node>,
        transition: Transition,
        anim: Anim,
    },
    /// `image(&vm.url)` / `asset_image("name")`.
    Image {
        src: ImageSrc,
        resize: Resize,
        tint: Option<u32>,
        mods: Mods,
    },
    /// `progress_bar(vm.fraction)`: a horizontal bar filled to `value` (0.0 ..= 1.0) in `tint`
    /// (default `PRIMARY`); the track is the box background (`.background(..)`), the size comes from
    /// `.height(..)` (required) and the layout.
    Progress {
        value: NumRef,
        tint: Option<u32>,
        span: Span,
        mods: Mods,
    },
    /// `input(&vm.text)`: single- or multi-line text field.
    Input {
        value: StrExpr,
        props: Box<InputProps>,
        mods: Mods,
    },
    /// `spinner()`: the system's indeterminate activity indicator, in `.tint(..)`.
    Spinner {
        tint: Option<u32>,
        mods: Mods,
    },
    /// `list(&vm.items, |row| view)`: lazily built rows keyed by the row's `id`.
    List {
        /// Path of the `Vec<Record>` (a vm or an enclosing row path).
        items: Vec<String>,
        /// Name of the closure parameter.
        row: String,
        body: Box<Node>,
        props: Box<ListProps>,
        mods: Mods,
    },
    /// Call of a `#[rn::component]` function.
    Component {
        name: String,
        args: Vec<Arg>,
        span: Span,
        mods: Mods,
    },
    If {
        cond: BoolExpr,
        then: Box<Node>,
        otherwise: Box<Node>,
    },
    /// `deck(vm, ui)`: a `#[rn::fragment]` of the same view model, replaced by its body when the app
    /// is analysed (generators never see it).
    Fragment {
        name: String,
        span: Span,
    },
    Empty,
}

impl Node {
    /// The views directly inside this one: stack children, wrapped views, list parts, branches,
    /// views passed to native views.
    pub fn children_mut(&mut self) -> Vec<&mut Node> {
        match self {
            Node::Flex { children, .. } | Node::Overlay { children, .. } => children.iter_mut().collect(),
            Node::Pressable { child, .. }
            | Node::Scroll { child, .. }
            | Node::Modal { child, .. }
            | Node::Visible { child, .. } => vec![&mut **child],
            Node::List { body, props, .. } => {
                let props = &mut **props;
                let mut v = vec![&mut **body];
                for part in [&mut props.header, &mut props.footer, &mut props.empty, &mut props.separator]
                    .into_iter()
                    .flatten()
                {
                    v.push(&mut **part);
                }
                if let Some(sec) = &mut props.sections {
                    v.push(&mut *sec.header);
                }
                v
            }
            Node::Component { args, .. } => args
                .iter_mut()
                .filter_map(|a| if let Arg::View(n) = a { Some(&mut **n) } else { None })
                .collect(),
            Node::If { then, otherwise, .. } => vec![&mut **then, &mut **otherwise],
            Node::Text { .. }
            | Node::Button { .. }
            | Node::Image { .. }
            | Node::Progress { .. }
            | Node::Spinner { .. }
            | Node::Input { .. }
            | Node::Fragment { .. }
            | Node::Empty => vec![],
        }
    }

    pub fn mods(&self) -> Option<&Mods> {
        match self {
            Node::Flex { mods, .. }
            | Node::Overlay { mods, .. }
            | Node::Text { mods, .. }
            | Node::Button { mods, .. }
            | Node::Pressable { mods, .. }
            | Node::Scroll { mods, .. }
            | Node::List { mods, .. }
            | Node::Input { mods, .. }
            | Node::Image { mods, .. }
            | Node::Progress { mods, .. }
            | Node::Spinner { mods, .. }
            | Node::Component { mods, .. } => Some(mods),
            Node::If { .. } | Node::Visible { .. } | Node::Modal { .. } | Node::Fragment { .. } | Node::Empty => None,
        }
    }

    pub fn mods_mut(&mut self) -> Option<&mut Mods> {
        match self {
            Node::Flex { mods, .. }
            | Node::Overlay { mods, .. }
            | Node::Text { mods, .. }
            | Node::Button { mods, .. }
            | Node::Pressable { mods, .. }
            | Node::Scroll { mods, .. }
            | Node::List { mods, .. }
            | Node::Input { mods, .. }
            | Node::Image { mods, .. }
            | Node::Progress { mods, .. }
            | Node::Spinner { mods, .. }
            | Node::Component { mods, .. } => Some(mods),
            Node::If { .. } | Node::Visible { .. } | Node::Modal { .. } | Node::Fragment { .. } | Node::Empty => None,
        }
    }

    /// The subtree has its own controls (buttons, pressables, inputs) besides this node itself.
    pub fn has_inner_controls(&self) -> bool {
        struct V(usize);
        impl Visitor for V {
            fn node(&mut self, n: &Node) {
                if matches!(n, Node::Button { .. } | Node::Pressable { .. } | Node::Input { .. }) {
                    self.0 += 1;
                }
            }
        }
        let mut v = V(0);
        self.walk(&mut v);
        v.0 > usize::from(matches!(self, Node::Button { .. } | Node::Pressable { .. } | Node::Input { .. }))
    }

    /// Visits every node, string and condition in the tree (source order).
    pub fn walk(&self, v: &mut dyn Visitor) {
        v.node(self);
        if let Some(m) = self.mods() {
            if let Some(l) = &m.a11y_label {
                v.str(l);
            }
            if let Some(k) = &m.key {
                v.str(k);
            }
            for (c, _) in &m.effects {
                c.walk(v);
            }
            if let Some(h) = &m.double_tap {
                v.handler(h);
            }
            for (_, h) in &m.swipes {
                v.handler(h);
            }
        }
        match self {
            Node::Flex { children, .. } | Node::Overlay { children, .. } => {
                children.iter().for_each(|c| c.walk(v))
            }
            Node::Text { text, .. } => v.str(text),
            Node::Button { label, press, .. } => {
                v.str(label);
                press.walk(v);
            }
            Node::Pressable { child, press, .. } => {
                child.walk(v);
                press.walk(v);
            }
            Node::Scroll { child, props, .. } => {
                if let Some(e) = &props.enabled {
                    e.walk(v);
                }
                for (_, h) in props.events() {
                    v.handler(h);
                }
                if let Some(h) = &props.on_refresh {
                    v.handler(h);
                }
                for e in [&props.refreshing, &props.refresh_enabled]
                    .into_iter()
                    .flatten()
                {
                    e.walk(v);
                }
                if let Some(t) = &props.refresh_title {
                    v.str(t);
                }
                child.walk(v);
            }
            Node::Modal { cond, child, on_dismiss } => {
                cond.walk(v);
                child.walk(v);
                v.handler(on_dismiss);
            }
            Node::Visible { cond, child, .. } => {
                cond.walk(v);
                child.walk(v);
            }
            Node::Image { src, .. } => {
                if let ImageSrc::Url(u) | ImageSrc::AssetNamed(u) = src {
                    v.str(u);
                }
            }
            Node::Progress { .. } | Node::Spinner { .. } => {}
            Node::Input { value, props, .. } => {
                v.str(value);
                if let Some(p) = &props.placeholder {
                    v.str(p);
                }
                for h in [
                    &props.on_change,
                    &props.on_submit,
                    &props.on_focus,
                    &props.on_blur,
                ]
                .into_iter()
                .flatten()
                {
                    v.handler(h);
                }
                if let Some(e) = &props.enabled {
                    e.walk(v);
                }
            }
            Node::List { body, props, .. } => {
                for n in [&props.header, &props.footer, &props.empty, &props.separator]
                    .into_iter()
                    .flatten()
                {
                    n.walk(v);
                }
                for h in [&props.on_refresh, &props.on_end_reached, &props.on_reorder, &props.on_viewable]
                    .into_iter()
                    .flatten()
                {
                    v.handler(h);
                }
                for (_, h) in props.scroll.events() {
                    v.handler(h);
                }
                for e in [&props.refreshing, &props.scroll.enabled].into_iter().flatten() {
                    e.walk(v);
                }
                if let Some(sec) = &props.sections {
                    sec.header.walk(v);
                }
                body.walk(v);
            }
            Node::Component { args, .. } => {
                for a in args {
                    match a {
                        Arg::Str(s) => v.str(s),
                        Arg::Bool(b) => b.walk(v),
                        Arg::Handler(h) => v.handler(h),
                        Arg::View(n) => n.walk(v),
                        Arg::Num(_) | Arg::Field(_) | Arg::Param(_) | Arg::Color(_) | Arg::Colors(_) => {}
                    }
                }
            }
            Node::If {
                cond,
                then,
                otherwise,
            } => {
                cond.walk(v);
                then.walk(v);
                otherwise.walk(v);
            }
            Node::Fragment { .. } | Node::Empty => {}
        }
    }
}

/// Callbacks for [`Node::walk`]; all default to no-ops.
pub trait Visitor {
    fn node(&mut self, _n: &Node) {}
    fn str(&mut self, _s: &StrExpr) {}
    fn bool(&mut self, _b: &BoolExpr) {}
    fn handler(&mut self, _h: &Handler) {}
}

#[derive(Debug, Clone)]
pub enum StrExpr {
    Literal(String),
    VmField(Vec<String>),
    /// `tr!("key")`; the span lets the CLI report unknown keys at the call site.
    Tr {
        key: String,
        span: Span,
    },
    /// A `Str` parameter of the enclosing component.
    Param(String),
}

#[derive(Debug, Clone)]
pub enum BoolExpr {
    Literal(bool),
    VmField(Vec<String>),
    State(String),
    /// `ui.busy()`: an event sent to an async `handle` is in flight.
    Busy,
    /// `ui.dark_mode()`: the app shows the dark appearance.
    Dark,
    /// `ui.color_scheme_is(ColorScheme::X)`: the scheme the app chose (0 system, 1 light, 2 dark).
    SchemeIs(u8),
    /// A `bool` parameter of the enclosing component.
    Param(String),
    Not(Box<BoolExpr>),
    And(Box<BoolExpr>, Box<BoolExpr>),
    Or(Box<BoolExpr>, Box<BoolExpr>),
}

/// Settings of `scroll(..)`.
#[derive(Debug, Clone)]
pub struct ScrollProps {
    /// Scrolls horizontally.
    pub horizontal: bool,
    /// Stops on multiples of the scroll view's size.
    pub paging: bool,
    /// Scroll indicators shown (default `true`).
    pub indicators: bool,
    /// Scrolling by the user enabled (default: always).
    pub enabled: Option<BoolExpr>,
    /// Scroll events, at most every `throttle_ms`, never per frame.
    pub on_scroll: Option<Handler>,
    pub throttle_ms: f64,
    /// Drag begin / end, momentum begin / end, content size change.
    pub on_begin_drag: Option<Handler>,
    pub on_end_drag: Option<Handler>,
    pub on_momentum_begin: Option<Handler>,
    pub on_momentum_end: Option<Handler>,
    pub on_content_size_change: Option<Handler>,
    /// `.scroll_ref(r)`: the `ui.scroll_ref()` handle whose methods act on this scroll view.
    pub scroll_ref: Option<String>,
    /// The initial offset (x, y).
    pub content_offset: Option<(f64, f64)>,
    /// Snap points (an interval or offsets), their alignment, and snapping before / after them.
    pub snap: Option<SnapPoints>,
    pub snap_align: SnapAlign,
    pub snap_to_start: bool,
    pub snap_to_end: bool,
    /// A fling stops at the next snap point.
    pub disable_interval_momentum: bool,
    /// Deceleration rate as a number (`DECELERATION_NORMAL` is the platform default).
    pub deceleration: Option<f64>,
    /// Pull to refresh: handler, refreshing, tint, title (iOS), enabled.
    pub on_refresh: Option<Handler>,
    pub refreshing: Option<BoolExpr>,
    pub refresh_tint: Option<u32>,
    pub refresh_title: Option<StrExpr>,
    pub refresh_enabled: Option<BoolExpr>,
    /// Space around the content inside the scroll range.
    pub content_inset: Option<Insets>,
    /// Scroll indicator insets (top, left, bottom, right).
    pub indicator_insets: Option<Insets>,
    /// Content smaller than the scroll view is centred along the scroll axis.
    pub center_content: bool,
    /// `Some(false)`: no edge effect (iOS bounce, Android stretch).
    pub bounces: Option<bool>,
    /// Edge effect also when the content fits (along the scroll axis).
    pub always_bounce: Option<bool>,
    pub keyboard: ScrollKeyboard,
}

/// What a scroll view or list does with the keyboard.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScrollKeyboard {
    /// `.keyboard_persists_taps()`: taps inside leave the keyboard up (by default a tap that no
    /// button, pressable or text field inside takes hides it).
    pub persist_taps: bool,
    /// `.keyboard_dismiss(KeyboardDismiss::OnDrag)`: dragging hides the keyboard.
    pub dismiss: KeyboardDismiss,
}

/// When dragging a scroll view hides the keyboard.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum KeyboardDismiss {
    #[default]
    None,
    OnDrag,
    /// iOS: the keyboard follows the finger; Android: as `OnDrag`.
    Interactive,
}

/// Where an image comes from.
#[derive(Debug, Clone)]
pub enum ImageSrc {
    /// `assets/images/<name>.png`, bundled with the app.
    Asset { name: String, span: Span },
    /// A remote URL, loaded and cached natively.
    Url(StrExpr),
    /// `asset_image(&vm.name)`: a bundled image chosen by data (an icon per row); nothing is drawn
    /// for an unknown name.
    AssetNamed(StrExpr),
}

/// How an image fills its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Resize {
    #[default]
    Cover,
    Contain,
    Stretch,
}

/// Keyboard layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Keyboard {
    #[default]
    Default,
    Email,
    Number,
    Decimal,
    Phone,
    Url,
}

/// Automatic capitalization of typed text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Capitalize {
    None,
    Words,
    #[default]
    Sentences,
    Characters,
}

/// The label of the keyboard's return key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReturnKey {
    #[default]
    Default,
    Done,
    Go,
    Next,
    Search,
    Send,
}

/// Props of `input(..)`.
#[derive(Debug, Clone, Default)]
pub struct InputProps {
    pub placeholder: Option<StrExpr>,
    /// `ui.send_with(Ev::Changed)`: the variant carries the new text (`Changed(String)`).
    pub on_change: Option<Handler>,
    pub on_submit: Option<Handler>,
    pub on_focus: Option<Handler>,
    pub on_blur: Option<Handler>,
    pub keyboard: Keyboard,
    pub capitalize: Capitalize,
    pub autocorrect: Option<bool>,
    pub return_key: ReturnKey,
    pub secure: bool,
    pub multiline: bool,
    pub max_length: Option<u32>,
    pub enabled: Option<BoolExpr>,
    pub auto_focus: bool,
    /// The text's font and color, and the placeholder's color.
    pub font: Option<theme::FontSpec>,
    pub color: Option<u32>,
    pub placeholder_color: Option<u32>,
    /// No box of its own: the container draws it.
    pub plain: bool,
}

/// Props of `list(..)`.
#[derive(Debug, Clone)]
pub struct ListProps {
    /// `each(&vm.items, |row| ..)`: every row built at once inside the enclosing stack, not a lazy
    /// scrolling list.
    pub each: bool,
    pub horizontal: bool,
    /// The first row at the bottom (right when horizontal): a chat.
    pub inverted: bool,
    pub indicators: bool,
    pub header: Option<Box<Node>>,
    pub footer: Option<Box<Node>>,
    /// Shown instead of the rows when there are none.
    pub empty: Option<Box<Node>>,
    /// Between rows, not before the first or after the last.
    pub separator: Option<Box<Node>>,
    /// Padding of the content inside the scrolling area.
    pub content_padding: Option<Insets>,
    pub on_refresh: Option<Handler>,
    pub refreshing: Option<BoolExpr>,
    pub refresh_tint: Option<u32>,
    /// `.on_reorder(ui.send_with(Ev::Moved))`: long press and drag a row to move it; the event gets
    /// `{ from, to }` (indexes).
    pub on_reorder: Option<Handler>,
    /// Once per content length, when the end is closer than
    /// `end_threshold` × the visible length.
    pub on_end_reached: Option<Handler>,
    pub end_threshold: f64,
    pub keyboard: ScrollKeyboard,
    /// `.columns(n)`: a grid of `n` equal columns (vertical lists); header, footer and empty view
    /// span the whole width.
    pub columns: u32,
    /// Grid only: space between columns and between rows of cells.
    pub column_gap: f64,
    pub row_gap: f64,
    /// `section_list(..)`: the sections, their headers and where their rows are.
    pub sections: Option<Box<Sections>>,
    /// Section headers stay at the top while their rows scroll (default `true`).
    pub sticky_headers: bool,
    /// The scroll view props a list takes: scroll events and their throttle, `scroll_ref`,
    /// `scroll_enabled` (the others stay at their defaults).
    pub scroll: ScrollProps,
    /// `.on_viewable_items_changed(ui.send_with(Ev::Seen))`: `{ first, last }` visible row indexes.
    pub on_viewable: Option<Handler>,
    /// Percent of a row that must be visible to count (0: any part).
    pub viewable_percent: f64,
    /// Starts scrolled to this row.
    pub initial_index: Option<u32>,
    /// Rows added before the visible ones keep what is on screen in place.
    pub maintain_position: bool,
    /// With `maintain_position`: this close to the start, added rows are scrolled into view.
    pub autoscroll_threshold: Option<f64>,
}

/// `section_list(&vm.groups, |g| &g.items, |g| header, |row| ..)`.
#[derive(Debug, Clone)]
pub struct Sections {
    /// Name of the section closure parameter (the rows closure and the header share it).
    pub var: String,
    /// Path of a section's rows (starts at `@var`).
    pub rows: Vec<String>,
    pub header: Box<Node>,
}

impl Default for ListProps {
    fn default() -> Self {
        ListProps {
            each: false,
            horizontal: false,
            inverted: false,
            indicators: true,
            keyboard: ScrollKeyboard::default(),
            header: None,
            footer: None,
            empty: None,
            separator: None,
            content_padding: None,
            on_refresh: None,
            refreshing: None,
            refresh_tint: None,
            on_end_reached: None,
            on_reorder: None,
            end_threshold: 0.5,
            columns: 1,
            column_gap: 0.0,
            row_gap: 0.0,
            sections: None,
            sticky_headers: true,
            scroll: ScrollProps::default(),
            on_viewable: None,
            viewable_percent: 0.0,
            initial_index: None,
            maintain_position: false,
            autoscroll_threshold: None,
        }
    }
}

/// Edge insets in points (= dp): top, left, bottom, right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Insets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

/// Lowest `scroll_event_throttle` (ms): scroll offsets do not cross into Rust every frame.
pub const MIN_SCROLL_THROTTLE_MS: f64 = 50.0;
/// Default `scroll_event_throttle` (ms).
pub const DEFAULT_SCROLL_THROTTLE_MS: f64 = 100.0;

impl ScrollProps {
    /// Event handlers in a fixed order: (generated name, handler).
    pub fn events(&self) -> Vec<(&'static str, &Handler)> {
        [
            ("onScroll", &self.on_scroll),
            ("onScrollBeginDrag", &self.on_begin_drag),
            ("onScrollEndDrag", &self.on_end_drag),
            ("onMomentumScrollBegin", &self.on_momentum_begin),
            ("onMomentumScrollEnd", &self.on_momentum_end),
            ("onContentSizeChange", &self.on_content_size_change),
        ]
        .into_iter()
        .filter_map(|(n, h)| h.as_ref().map(|h| (n, h)))
        .collect()
    }
}

impl Default for ScrollProps {
    fn default() -> Self {
        ScrollProps {
            horizontal: false,
            paging: false,
            indicators: true,
            enabled: None,
            on_scroll: None,
            throttle_ms: DEFAULT_SCROLL_THROTTLE_MS,
            on_begin_drag: None,
            on_end_drag: None,
            on_momentum_begin: None,
            on_momentum_end: None,
            on_content_size_change: None,
            scroll_ref: None,
            content_offset: None,
            snap: None,
            snap_align: SnapAlign::Start,
            snap_to_start: true,
            snap_to_end: true,
            disable_interval_momentum: false,
            deceleration: None,
            on_refresh: None,
            refreshing: None,
            refresh_tint: None,
            refresh_title: None,
            refresh_enabled: None,
            content_inset: None,
            indicator_insets: None,
            center_content: false,
            bounces: None,
            always_bounce: None,
            keyboard: ScrollKeyboard::default(),
        }
    }
}

impl Press {
    fn walk(&self, v: &mut dyn Visitor) {
        if let Some(e) = &self.enabled {
            e.walk(v);
        }
        if let Some(h) = &self.on_press {
            v.handler(h);
        }
        if let Some(h) = &self.on_long_press {
            v.handler(h);
        }
    }
}

impl BoolExpr {
    fn walk(&self, v: &mut dyn Visitor) {
        v.bool(self);
        match self {
            BoolExpr::Not(x) => x.walk(v),
            BoolExpr::And(a, b) | BoolExpr::Or(a, b) => {
                a.walk(v);
                b.walk(v);
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone)]
pub enum Handler {
    /// `ui.send(Ev::X)` or `ui.send(Ev::X(arg))` (one value: a vm or row field or a literal).
    Send {
        enum_name: String,
        variant: String,
        args: Vec<Arg>,
    },
    Toggle(String),
    /// A `Handler` parameter of the enclosing component.
    Param(String),
    /// `ui.send_with(Event::Variant)`: an event whose payload (a record) is filled from the data the
    /// view reports (scroll metrics). `realnative check` validates the record's fields.
    SendWith {
        enum_name: String,
        variant: String,
        span: Span,
    },
    /// `r.scroll_to(x, y, animated)` / `r.scroll_to_end(animated)` / `r.flash_indicators()` on a
    /// `ui.scroll_ref()`.
    Scroll {
        target: String,
        action: ScrollAction,
    },
    /// `ui.push(screen)` / `ui.push_with(screen, args)`: opens `screen` on the current stack. `args`
    /// are the constructor parameters of the screen's logic object.
    Push(Route),
    /// `ui.present(screen)` / `ui.present_with(screen, args)`: opens `screen` in a sheet with its own stack.
    Present(Route),
    /// `ui.pop()`: back one screen.
    Pop,
    /// `ui.confirm(title, message, action_label, handler)` / `ui.confirm_destructive(..)`: a system
    /// dialog; `handler` runs if the user confirms. `id` numbers the dialogs of a screen.
    Confirm(Box<Confirm>),
    /// `ui.open_url(url)`: opens a link with the system (browser, mail, phone, other apps).
    OpenUrl(StrExpr),
    /// `ui.set_color_scheme(ColorScheme::X)`: 0 system, 1 light, 2 dark; kept across launches.
    SetColorScheme(u8),
    /// `ui.pop_to_root()`.
    PopToRoot,
    /// `ui.dismiss()`: closes the sheet the screen is in.
    Dismiss,
    /// `ui.select_tab(screen)`: shows the tab whose root is `screen` (its stack as it was).
    SelectTab(String),
    /// `ui.send(E::X).then(h)` / `.then_if(vm.flag, h)`: `h` runs after app logic handled the event
    /// (also an async one); `cond` reads the view model the event returned.
    Then {
        first: Box<Handler>,
        cond: Option<BoolExpr>,
        next: Box<Handler>,
        /// Further `.then(..)` / `.then_if(..)` of the chain, in order (each with its condition).
        more: Vec<(Option<BoolExpr>, Handler)>,
    },
}

#[derive(Debug, Clone)]
pub struct Confirm {
    pub id: usize,
    pub title: StrExpr,
    pub message: StrExpr,
    pub action: StrExpr,
    pub cancel: StrExpr,
    pub destructive: bool,
    pub then: Handler,
}

/// `ui.alert(vm.flag, title, message, on_dismiss);`: a system alert shown while `vm.flag` is true;
/// closing it runs `on_dismiss` (app logic clears the flag).
#[derive(Debug, Clone)]
pub struct Alert {
    pub when: BoolExpr,
    pub title: StrExpr,
    pub message: StrExpr,
    pub ok: StrExpr,
    pub on_dismiss: Handler,
}

/// Target of a navigation handler.
#[derive(Debug, Clone)]
pub struct Route {
    pub screen: String,
    pub args: Vec<Arg>,
    pub span: Span,
}

/// Scroll view methods.
#[derive(Debug, Clone, PartialEq)]
pub enum ScrollAction {
    To { x: f64, y: f64, animated: bool },
    ToEnd { animated: bool },
    FlashIndicators,
    /// `list(..)`: the row at `index`, placed at `position` (0 start, 0.5 middle, 1 end) of the
    /// visible area.
    ToIndex { index: ScrollValue, position: f64, animated: bool },
    /// `list(..)`: the row whose `id` is `id`.
    ToId { id: ScrollValue, position: f64, animated: bool },
    /// `section_list(..)`: the header of the section at `index`.
    ToSection { index: ScrollValue, animated: bool },
}

/// A row index or id given to a scroll method: a literal or a view-model / row field.
#[derive(Debug, Clone, PartialEq)]
pub enum ScrollValue {
    Int(i64),
    Str(String),
    Field(Vec<String>),
}

/// Argument of a component call. The shape is syntactic; rustc checks the types against the
/// component's signature (the UI crate is ordinary Rust).
#[derive(Debug, Clone)]
pub enum Arg {
    Str(StrExpr),
    Bool(BoolExpr),
    Num(f64),
    Handler(Handler),
    /// `vm.a.b` (a string, bool or number field).
    Field(Vec<String>),
    /// A parameter of the enclosing component, passed through.
    Param(String),
    /// Native view arguments: a color (`theme::X` or `rgb(..)`), a list of colors, a view (a slot).
    Color(u32),
    Colors(Vec<u32>),
    View(Box<Node>),
}

const HINT: &str = "not supported in RealNative UI; move this computation into app-logic and expose the result in the view model";

fn err<T>(tokens: impl quote::ToTokens, msg: impl std::fmt::Display) -> syn::Result<T> {
    Err(syn::Error::new_spanned(tokens, msg))
}

/// Reads `logic = Type` from the arguments of `#[rn::screen(..)]`.
pub fn screen_logic_from_attr(attr: proc_macro2::TokenStream, f: &ItemFn) -> syn::Result<String> {
    match syn::parse2::<syn::MetaNameValue>(attr) {
        Ok(nv) if nv.path.is_ident("logic") => match &nv.value {
            Expr::Path(p) if p.path.get_ident().is_some() => {
                Ok(p.path.get_ident().unwrap().to_string())
            }
            other => err(
                other,
                "expected an app-logic type name: `#[rn::screen(logic = Counter)]`",
            ),
        },
        _ => Err(syn::Error::new(
            f.sig.ident.span(),
            "expected `#[rn::screen(logic = Type)]`",
        )),
    }
}

fn attr_named<'a>(f: &'a ItemFn, name: &str) -> Option<&'a syn::Attribute> {
    f.attrs
        .iter()
        .find(|a| a.path().segments.last().is_some_and(|s| s.ident == name))
}

/// Finds and parses every `#[rn::screen]` / `#[screen]` function in a file.
pub fn screens_in_file(file: &syn::File) -> Vec<syn::Result<Screen>> {
    fns(file)
        .filter_map(|f| {
            let attr = attr_named(f, "screen")?;
            let args = match &attr.meta {
                syn::Meta::List(l) => l.tokens.clone(),
                _ => proc_macro2::TokenStream::new(),
            };
            Some(screen_logic_from_attr(args, f).and_then(|logic| parse_screen(&logic, f)))
        })
        .collect()
}

/// `#[rn::fragment] pub fn deck(vm: &TodayVm, ui: &Ui<TodayEvent>) -> View { .. }`: a part of a
/// screen shared by screens with the same view model and events, inlined where it is called
/// (`deck(vm, ui)`).
#[derive(Debug, Clone)]
pub struct Fragment {
    pub name: String,
    pub vm_type: String,
    pub event_type: String,
    pub body: Node,
}

/// Finds and parses every `#[rn::fragment]` function in a file.
pub fn fragments_in_file(file: &syn::File) -> Vec<(syn::Result<Fragment>, Span)> {
    fns(file)
        .filter(|f| attr_named(f, "fragment").is_some())
        .map(|f| (parse_fragment(f), f.sig.ident.span()))
        .collect()
}

/// A fragment: the screen signature (`vm`, `ui`) and one view expression; no statements.
pub fn parse_fragment(f: &ItemFn) -> syn::Result<Fragment> {
    let mut inputs = f.sig.inputs.iter();
    let vm_type = typed_arg(inputs.next(), &f.sig, "vm")?;
    let ui_type = typed_arg(inputs.next(), &f.sig, "ui")?;
    if let Some(extra) = inputs.next() {
        return err(extra, "a fragment takes exactly two parameters: `vm: &XxxVm, ui: &Ui<XxxEvent>`");
    }
    let event_type = ui_type
        .strip_prefix("Ui<")
        .and_then(|s| s.strip_suffix('>'))
        .map(str::to_string)
        .ok_or_else(|| syn::Error::new(f.sig.span(), "second parameter must be `ui: &Ui<EventType>`"))?;
    let ctx = Ctx {
        apply_depth: Default::default(),
        confirms: Default::default(),
        rows: Default::default(),
        title: None,
        states: vec![],
        scroll_refs: vec![],
        params: None,
    };
    let body = match f.block.stmts.as_slice() {
        [Stmt::Expr(e, None)] => ctx.node(e)?,
        _ => {
            return err(
                &f.block,
                "a fragment body is exactly one view expression; `ui.title`, `ui.alert`, `ui.on_appear`, `ui.on_disappear` stay on the screen",
            );
        }
    };
    if handlers(&body).iter().any(|h| matches!(h, Handler::Confirm(_))) {
        return err(&f.block, "`ui.confirm(..)` inside a fragment is not supported yet: put it on the screen");
    }
    Ok(Fragment { name: f.sig.ident.to_string(), vm_type, event_type, body })
}

/// Replaces `deck(vm, ui)` calls in a screen body with the fragments' bodies (fragments may call
/// fragments). Returns the calls that could not be inlined: (span, message).
pub fn inline_fragments(
    body: &mut Node,
    fragments: &std::collections::HashMap<String, Fragment>,
    vm_type: &str,
    event_type: &str,
) -> Vec<(Span, String)> {
    let mut errors = vec![];
    inline_into(body, fragments, vm_type, event_type, 0, &mut errors);
    errors
}

fn inline_into(
    n: &mut Node,
    fragments: &std::collections::HashMap<String, Fragment>,
    vm_type: &str,
    event_type: &str,
    depth: usize,
    errors: &mut Vec<(Span, String)>,
) {
    if let Node::Fragment { name, span } = n {
        let (name, span) = (name.clone(), *span);
        match fragments.get(&name) {
            None => errors.push((span, format!("`{name}(vm, ui)`: no `#[rn::fragment] fn {name}` in app-ui"))),
            Some(_) if depth > 16 => errors.push((span, format!("fragment `{name}` calls itself"))),
            Some(f) if f.vm_type != vm_type || f.event_type != event_type => errors.push((
                span,
                format!(
                    "fragment `{name}` is for `{}` / `{}`, this screen has `{vm_type}` / `{event_type}`",
                    f.vm_type, f.event_type
                ),
            )),
            Some(f) => {
                *n = f.body.clone();
                inline_into(n, fragments, vm_type, event_type, depth + 1, errors);
            }
        }
        return;
    }
    for c in n.children_mut() {
        inline_into(c, fragments, vm_type, event_type, depth, errors);
    }
}

/// Finds and parses every `#[rn::component]` function and `#[rn::native_view]` declaration in a file.
pub fn components_in_file(file: &syn::File) -> Vec<(syn::Result<Component>, Span)> {
    let mut out: Vec<_> = fns(file)
        .filter(|f| attr_named(f, "component").is_some())
        .map(|f| (parse_component(f), f.sig.ident.span()))
        .collect();
    for item in &file.items {
        // A function without a body is not an `Item::Fn` for syn.
        if let syn::Item::Verbatim(ts) = item
            && let Ok(f) = syn::parse2::<syn::ForeignItemFn>(ts.clone())
            && f.attrs.iter().any(|a| a.path().segments.last().is_some_and(|s| s.ident == "native_view"))
        {
            out.push((parse_native_view(&f.sig), f.sig.ident.span()));
        }
    }
    out
}

/// Parameter types of a `#[rn::native_view]`.
pub const NATIVE_PARAM_TYPES: &str =
    "`Str`, `bool`, `f64`, `Handler`, `BoolHandler`, `TextHandler`, `NumHandler`, `Color`, `&[Color]`, `&[String]` or `View`";

/// `#[rn::native_view] pub fn confetti(active: bool, colors: &[Color]) -> View;`: a view the app
/// draws natively (`ConfettiView` in Swift and Kotlin), called from the DSL like a component.
pub fn parse_native_view(sig: &syn::Signature) -> syn::Result<Component> {
    let mut params = vec![];
    for input in &sig.inputs {
        let FnArg::Typed(pt) = input else {
            return err(input, "a native view is a free function");
        };
        let Pat::Ident(id) = &*pt.pat else {
            return err(&pt.pat, "expected a parameter name");
        };
        let ty = &pt.ty;
        let kind = match quote::quote!(#ty).to_string().replace(' ', "").as_str() {
            "Str" => ParamKind::Str,
            "bool" => ParamKind::Bool,
            "f64" => ParamKind::Num,
            "Handler" => ParamKind::Handler,
            "BoolHandler" => ParamKind::ValueHandler(ValueType::Bool),
            "TextHandler" => ParamKind::ValueHandler(ValueType::Text),
            "NumHandler" => ParamKind::ValueHandler(ValueType::Num),
            "Color" => ParamKind::Color,
            "&[Color]" => ParamKind::Colors,
            "&[String]" => ParamKind::Strs,
            "View" => ParamKind::View,
            _ => return err(ty, format!("native view parameters must be {NATIVE_PARAM_TYPES}")),
        };
        params.push(Param { name: id.ident.to_string(), kind });
    }
    match &sig.output {
        syn::ReturnType::Type(_, t) if quote::quote!(#t).to_string() == "View" => {}
        _ => return err(sig, "a native view returns `View`"),
    }
    Ok(Component { name: sig.ident.to_string(), params, body: Node::Empty, native: true })
}

/// Finds the `#[rn::app]` / `#[app]` function in a file, if any.
pub fn app_in_file(file: &syn::File) -> Option<syn::Result<AppDef>> {
    fns(file)
        .find(|f| attr_named(f, "app").is_some())
        .map(parse_app)
}

/// `stack(screen)` or `tabs![tab(screen, title), ..]`, optionally followed by `.link(pattern, screen)`
/// calls and one `.gate(check, screen)`.
pub fn parse_app(f: &ItemFn) -> syn::Result<AppDef> {
    if !f.sig.inputs.is_empty() {
        return err(&f.sig.inputs, "`#[rn::app]` takes no parameters");
    }
    let ctx = Ctx {
        apply_depth: Default::default(),
        confirms: Default::default(),
        rows: Default::default(),
        title: None,
        states: vec![],
        scroll_refs: vec![],
        params: None,
    };
    let body = match f.block.stmts.as_slice() {
        [Stmt::Expr(e, None)] => e,
        _ => {
            return err(
                &f.block,
                "the body of `#[rn::app]` is `stack(screen)` or `tabs![tab(screen, title), ..]`",
            );
        }
    };
    // Deep links and the gate chained on the root: `tabs![..].link("p", s).gate(f, s)`.
    let mut links = vec![];
    let mut gate = None;
    let mut show_labels: Option<(bool, Span)> = None;
    let mut body = body;
    while let Expr::MethodCall(mc) = body
        && (mc.method == "link" || mc.method == "gate" || mc.method == "show_labels")
    {
        if mc.method == "show_labels" {
            let [Expr::Lit(syn::ExprLit { lit: Lit::Bool(b), .. })] = mc.args.iter().collect::<Vec<_>>().as_slice() else {
                return err(mc, "expected `.show_labels(false)`");
            };
            show_labels = Some((b.value, mc.span()));
            body = &mc.receiver;
            continue;
        }
        if mc.method == "gate" {
            let (Some(check), Some(screen), 2) = (mc.args.first(), mc.args.get(1), mc.args.len()) else {
                return err(mc, "expected `.gate(app_logic::signed_in, sign_in)`");
            };
            let check_name = match check {
                Expr::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
                _ => None,
            };
            let (Some(check_name), Some(screen_name)) = (check_name, ident_of(screen)) else {
                return err(mc, "expected `.gate(app_logic::signed_in, sign_in)`: an app-logic function and a screen");
            };
            if gate.is_some() {
                return err(mc, "one `.gate(..)` per app");
            }
            gate = Some(Gate {
                check: check_name,
                screen: screen_name,
                span: check.span(),
            });
            body = &mc.receiver;
            continue;
        }
        let [pat, screen] = [mc.args.first(), mc.args.get(1)];
        let (
            Some(Expr::Lit(syn::ExprLit {
                lit: Lit::Str(pat), ..
            })),
            Some(screen),
            2,
        ) = (pat, screen, mc.args.len())
        else {
            return err(mc, "expected `.link(\"path/{param}\", screen)`");
        };
        let Some(name) = ident_of(screen) else {
            return err(screen, "expected a screen function name");
        };
        links.push(Link {
            pattern: pat.value(),
            segments: parse_link_pattern(pat)?,
            screen: name,
            span: screen.span(),
        });
        body = &mc.receiver;
    }
    links.reverse();
    let mut root = parse_root(body, &ctx)?;
    if let Some((show, span)) = show_labels {
        match &mut root {
            AppRoot::Tabs(tabs) => tabs.iter_mut().for_each(|t| t.show_label = show),
            AppRoot::Stack(_) => return Err(syn::Error::new(span, "`.show_labels(..)` applies to `tabs![..]`")),
        }
    }
    Ok((root, links, gate))
}

fn parse_root(body: &Expr, ctx: &Ctx) -> syn::Result<AppRoot> {
    match body {
        Expr::Call(c) if path_name(&c.func).as_deref() == Some("stack") && c.args.len() == 1 => {
            match ident_of(&c.args[0]) {
                Some(n) => Ok(AppRoot::Stack(n)),
                None => err(&c.args[0], "expected a screen function name"),
            }
        }
        Expr::Macro(m) if m.mac.path.is_ident("tabs") => {
            let items = m.mac.parse_body_with(
                syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated,
            )?;
            let mut tabs = vec![];
            for e in &items {
                let (e, icon) = match e {
                    Expr::MethodCall(mc) if mc.method == "icon" && mc.args.len() == 1 => match &mc
                        .args[0]
                    {
                        Expr::Lit(syn::ExprLit {
                            lit: Lit::Str(s), ..
                        }) => (&*mc.receiver, Some(s.value())),
                        other => return err(other, "expected the asset name as a string literal"),
                    },
                    other => (other, None),
                };
                let Expr::Call(c) = e else {
                    return err(e, "expected `tab(screen, title)`");
                };
                if path_name(&c.func).as_deref() != Some("tab") || c.args.len() != 2 {
                    return err(e, "expected `tab(screen, title)`");
                }
                let Some(screen) = ident_of(&c.args[0]) else {
                    return err(&c.args[0], "expected a screen function name");
                };
                tabs.push(Tab {
                    screen,
                    icon,
                    show_label: true,
                    title: ctx.str_expr(&c.args[1])?,
                    span: c.args[0].span(),
                });
            }
            if tabs.len() < 2 {
                return err(m, "a tab bar needs at least two tabs");
            }
            Ok(AppRoot::Tabs(tabs))
        }
        other => err(
            other,
            "expected `stack(screen)` or `tabs![tab(screen, title), ..]`",
        ),
    }
}

impl AppRoot {
    /// Screens shown at the root (each starts a navigation stack).
    pub fn roots(&self) -> Vec<&str> {
        match self {
            AppRoot::Stack(s) => vec![s],
            AppRoot::Tabs(t) => t.iter().map(|t| t.screen.as_str()).collect(),
        }
    }

    pub fn tr_keys(&self) -> Vec<(String, Span)> {
        let mut c = KeyCollector(vec![]);
        if let AppRoot::Tabs(t) = self {
            t.iter().for_each(|t| c.str(&t.title));
        }
        c.0
    }
}

fn fns(file: &syn::File) -> impl Iterator<Item = &ItemFn> {
    file.items.iter().filter_map(|item| match item {
        syn::Item::Fn(f) => Some(f),
        _ => None,
    })
}

struct KeyCollector(Vec<(String, Span)>);
impl Visitor for KeyCollector {
    fn str(&mut self, s: &StrExpr) {
        if let StrExpr::Tr { key, span } = s {
            self.0.push((key.clone(), *span));
        }
    }
    fn handler(&mut self, h: &Handler) {
        match h {
            Handler::Confirm(c) => {
                for s in [&c.title, &c.message, &c.action, &c.cancel] {
                    self.str(s);
                }
                self.handler(&c.then);
            }
            Handler::OpenUrl(u) => self.str(u),
            Handler::Then { first, next, more, .. } => {
                self.handler(first);
                self.handler(next);
                for (_, h) in more {
                    self.handler(h);
                }
            }
            _ => {}
        }
    }
}

/// `ColorScheme::System|Light|Dark` → 0 / 1 / 2.
fn color_scheme(e: &Expr) -> syn::Result<u8> {
    let name = match e {
        Expr::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
        _ => None,
    };
    match name.as_deref() {
        Some("System") => Ok(0),
        Some("Light") => Ok(1),
        Some("Dark") => Ok(2),
        _ => Err(syn::Error::new_spanned(
            e,
            "expected `ColorScheme::System`, `ColorScheme::Light` or `ColorScheme::Dark`",
        )),
    }
}

/// Whether a view tree reads `ui.dark_mode()`.
pub fn uses_dark_mode(body: &Node) -> bool {
    struct V(bool);
    impl Visitor for V {
        fn bool(&mut self, b: &BoolExpr) {
            self.0 |= matches!(b, BoolExpr::Dark);
        }
    }
    let mut v = V(false);
    body.walk(&mut v);
    v.0
}

struct BusyFinder(bool);
impl Visitor for BusyFinder {
    fn bool(&mut self, b: &BoolExpr) {
        self.0 |= matches!(b, BoolExpr::Busy);
    }
}

/// All `tr!` keys used by a view tree, in source order.
pub fn tr_keys(body: &Node) -> Vec<(String, Span)> {
    let mut c = KeyCollector(vec![]);
    body.walk(&mut c);
    c.0
}

/// Every component call in a view tree: (name, arguments, span).
pub fn component_calls(body: &Node) -> Vec<(String, Vec<Arg>, Span)> {
    struct C(Vec<(String, Vec<Arg>, Span)>);
    impl Visitor for C {
        fn node(&mut self, n: &Node) {
            if let Node::Component {
                name, args, span, ..
            } = n
            {
                self.0.push((name.clone(), args.clone(), *span));
            }
        }
    }
    let mut c = C(vec![]);
    body.walk(&mut c);
    c.0
}

/// Every handler in the tree (source order).
pub fn handlers(body: &Node) -> Vec<Handler> {
    struct H(Vec<Handler>);
    impl Visitor for H {
        fn handler(&mut self, h: &Handler) {
            self.0.push(h.clone());
            if let Handler::Then { first, next, more, .. } = h {
                self.handler(first);
                self.handler(next);
                for (_, h) in more {
                    self.handler(h);
                }
            }
            if let Handler::Confirm(c) = h {
                self.handler(&c.then);
            }
        }
    }
    let mut h = H(vec![]);
    body.walk(&mut h);
    h.0
}

/// Fields of a record: (name, type) in declaration order.
pub type RecordFields = [(String, String)];

/// Scroll metrics an event record may receive with `ui.send_with(..)`, all `f64`, in points (= dp):
/// content offset, content size, viewport size.
pub const SCROLL_METRICS: [&str; 6] = [
    "x",
    "y",
    "content_width",
    "content_height",
    "viewport_width",
    "viewport_height",
];

/// `on_reorder`: the moved row's old and new index.
pub const REORDER_FIELDS: [&str; 2] = ["from", "to"];

/// `on_viewable_items_changed`: the first and last visible row index (-1: none).
pub const VIEWABLE_FIELDS: [&str; 2] = ["first", "last"];

impl LogicTypes {
    /// The record an event variant carries for `ui.send_with(..)`, or why it cannot be used.
    pub fn payload_record(
        &self,
        enum_name: &str,
        variant: &str,
    ) -> Result<(&str, &RecordFields), String> {
        let payload = self
            .variants
            .get(enum_name)
            .and_then(|vs| vs.get(variant))
            .ok_or_else(|| format!("`{enum_name}::{variant}` is not a variant of a `#[derive(uniffi::Enum)]` enum in app-logic"))?;
        let Some(ty) = payload else {
            return Err(format!(
                "`{enum_name}::{variant}` carries no data; use `ui.send({enum_name}::{variant})`"
            ));
        };
        let fields = self.record_fields.get(ty).ok_or_else(|| {
            format!("`{enum_name}::{variant}` must carry one `#[derive(uniffi::Record)]` struct: `{variant}(MyScroll)`")
        })?;
        for (name, t) in fields {
            let scroll = t == "f64" && SCROLL_METRICS.contains(&name.as_str());
            let reorder = t == "i64" && REORDER_FIELDS.contains(&name.as_str());
            let viewable = t == "i64" && VIEWABLE_FIELDS.contains(&name.as_str());
            if !scroll && !reorder && !viewable {
                return Err(format!(
                    "field `{ty}::{name}: {t}` cannot be filled by the view; event records take `f64` fields named {} (scroll events), `i64` fields `from`, `to` (`on_reorder`) or `i64` fields `first`, `last` (`on_viewable_items_changed`)",
                    SCROLL_METRICS.map(|m| format!("`{m}`")).join(", ")
                ));
            }
        }
        Ok((ty, fields))
    }
}

impl Screen {
    /// Whether the screen reads `ui.busy()`.
    pub fn uses_busy(&self) -> bool {
        let mut f = BusyFinder(false);
        self.body.walk(&mut f);
        f.0
    }

    /// All `tr!` keys used by the screen, in source order.
    pub fn tr_keys(&self) -> Vec<(String, Span)> {
        let mut c = KeyCollector(vec![]);
        if let Some(t) = &self.title {
            c.str(t);
        }
        for a in &self.alerts {
            c.str(&a.title);
            c.str(&a.message);
            c.str(&a.ok);
        }
        self.body.walk(&mut c);
        c.0
    }
}

/// `logic` comes from `#[rn::screen(logic = X)]`.
pub fn parse_screen(logic: &str, f: &ItemFn) -> syn::Result<Screen> {
    let name = f.sig.ident.to_string();
    let mut inputs = f.sig.inputs.iter();
    let vm_type = typed_arg(inputs.next(), &f.sig, "vm")?;
    let event_type = typed_arg(inputs.next(), &f.sig, "ui")?;
    if let Some(extra) = inputs.next() {
        return err(
            extra,
            "a screen takes exactly two parameters: `vm: &XxxVm, ui: &Ui<XxxEvent>`",
        );
    }
    let event_type = event_type
        .strip_prefix("Ui<")
        .and_then(|s| s.strip_suffix('>'))
        .map(str::to_string)
        .ok_or_else(|| {
            syn::Error::new(
                f.sig.span(),
                "second parameter must be `ui: &Ui<EventType>`",
            )
        })?;

    let mut ctx = Ctx {
        apply_depth: Default::default(),
        confirms: Default::default(),
        rows: Default::default(),
        title: None,
        states: vec![],
        scroll_refs: vec![],
        params: None,
    };
    let stmts = &f.block.stmts;
    let Some((last, init)) = stmts.split_last() else {
        return err(&f.block, "a screen must return a view expression");
    };
    let mut alerts = vec![];
    let mut on_appear = None;
    let mut on_disappear = None;
    let mut hides_tab_bar = false;
    let mut no_back_swipe = false;
    let mut background_image = None;
    let mut header_right = None;
    let mut background_color = None;
    for stmt in init {
        if let Stmt::Expr(Expr::MethodCall(mc), Some(_)) = stmt
            && mc.method == "background_color"
            && is_ident(&mc.receiver, "ui")
        {
            if mc.args.len() != 1 || background_color.is_some() {
                return err(mc, "expected one `ui.background_color(color);` per screen");
            }
            background_color = Some(rgb(&mc.args[0])?);
            continue;
        }
        if let Stmt::Expr(Expr::MethodCall(mc), Some(_)) = stmt
            && mc.method == "header_right"
            && is_ident(&mc.receiver, "ui")
        {
            if mc.args.len() != 1 || header_right.is_some() {
                return err(mc, "expected one `ui.header_right(view);` per screen");
            }
            header_right = Some(ctx.node(&mc.args[0])?);
            continue;
        }
        if let Stmt::Expr(Expr::MethodCall(mc), Some(_)) = stmt
            && mc.method == "background_image"
            && is_ident(&mc.receiver, "ui")
        {
            let name = match mc.args.first() {
                Some(Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(l), .. })) if mc.args.len() == 1 => l.value(),
                _ => return err(mc, "expected `ui.background_image(\"name\");` with the asset's name"),
            };
            if background_image.is_some() {
                return err(mc, "expected one `ui.background_image(..);` per screen");
            }
            background_image = Some((name, mc.span()));
            continue;
        }
        if let Stmt::Expr(Expr::MethodCall(mc), Some(_)) = stmt
            && mc.method == "hide_tab_bar"
            && is_ident(&mc.receiver, "ui")
        {
            if !mc.args.is_empty() || hides_tab_bar {
                return err(mc, "expected one `ui.hide_tab_bar();` per screen");
            }
            hides_tab_bar = true;
            continue;
        }
        if let Stmt::Expr(Expr::MethodCall(mc), Some(_)) = stmt
            && mc.method == "disable_back_swipe"
            && is_ident(&mc.receiver, "ui")
        {
            if !mc.args.is_empty() || no_back_swipe {
                return err(mc, "expected one `ui.disable_back_swipe();` per screen");
            }
            no_back_swipe = true;
            continue;
        }
        if let Stmt::Expr(Expr::MethodCall(mc), Some(_)) = stmt
            && mc.method == "on_appear"
            && is_ident(&mc.receiver, "ui")
        {
            if mc.args.len() != 1 || on_appear.is_some() {
                return err(mc, "expected one `ui.on_appear(handler);` per screen");
            }
            on_appear = Some(ctx.handler(&mc.args[0])?);
            continue;
        }
        if let Stmt::Expr(Expr::MethodCall(mc), Some(_)) = stmt
            && mc.method == "on_disappear"
            && is_ident(&mc.receiver, "ui")
        {
            if mc.args.len() != 1 || on_disappear.is_some() {
                return err(mc, "expected one `ui.on_disappear(handler);` per screen");
            }
            on_disappear = Some(ctx.handler(&mc.args[0])?);
            continue;
        }
        if let Stmt::Expr(Expr::MethodCall(mc), Some(_)) = stmt
            && mc.method == "title"
            && is_ident(&mc.receiver, "ui")
        {
            if mc.args.len() != 1 || ctx.title.is_some() {
                return err(mc, "expected one `ui.title(text);` per screen");
            }
            ctx.title = Some(ctx.str_expr(&mc.args[0])?);
            continue;
        }
        if let Stmt::Expr(Expr::MethodCall(mc), Some(_)) = stmt
            && mc.method == "alert"
            && is_ident(&mc.receiver, "ui")
        {
            let args: Vec<&Expr> = mc.args.iter().collect();
            let [w, t, m, ok, h] = args.as_slice() else {
                return err(
                    mc,
                    "expected `ui.alert(vm.flag, title, message, ok_label, on_dismiss);`",
                );
            };
            alerts.push(Alert {
                when: ctx.bool_expr(w)?,
                title: ctx.str_expr(t)?,
                message: ctx.str_expr(m)?,
                ok: ctx.str_expr(ok)?,
                on_dismiss: ctx.handler(h)?,
            });
            continue;
        }
        ctx.parse_let(stmt)?;
    }
    let body = match last {
        Stmt::Expr(e, None) => ctx.node(e)?,
        other => {
            return err(
                other,
                "the last statement must be the view expression (no `;`)",
            );
        }
    };
    Ok(Screen {
        name,
        logic: logic.to_string(),
        vm_type,
        event_type,
        states: ctx.states,
        scroll_refs: ctx.scroll_refs,
        title: ctx.title,
        hides_tab_bar,
        no_back_swipe,
        background_image,
        header_right,
        background_color,
        alerts,
        on_appear,
        on_disappear,
        body,
    })
}

/// Parameter types a component may take.
pub const PARAM_TYPES: &str = "`Str`, `bool`, `f64` or `Handler`";

/// `#[rn::component] pub fn stat(value: Str, label: Str) -> View { .. }`
pub fn parse_component(f: &ItemFn) -> syn::Result<Component> {
    let mut params = vec![];
    for input in &f.sig.inputs {
        let FnArg::Typed(pt) = input else {
            return err(input, "a component is a free function");
        };
        let Pat::Ident(id) = &*pt.pat else {
            return err(&pt.pat, "expected a parameter name");
        };
        let ty = &pt.ty;
        let kind = match quote::quote!(#ty).to_string().replace(' ', "").as_str() {
            "Str" => ParamKind::Str,
            "bool" => ParamKind::Bool,
            "f64" => ParamKind::Num,
            "Handler" => ParamKind::Handler,
            _ => {
                return err(
                    ty,
                    format!(
                        "component parameters must be {PARAM_TYPES}; components get data from the screen, not from the view model directly"
                    ),
                );
            }
        };
        params.push(Param {
            name: id.ident.to_string(),
            kind,
        });
    }
    let ctx = Ctx {
        apply_depth: Default::default(),
        confirms: Default::default(),
        rows: Default::default(),
        title: None,
        states: vec![],
        scroll_refs: vec![],
        params: Some(params.clone()),
    };
    let body = match f.block.stmts.as_slice() {
        [Stmt::Expr(e, None)] => ctx.node(e)?,
        _ => {
            return err(
                &f.block,
                "a component body is exactly one view expression (no `let`, no `;`)",
            );
        }
    };
    Ok(Component {
        name: f.sig.ident.to_string(),
        params,
        body,
        native: false,
    })
}

fn typed_arg(arg: Option<&FnArg>, sig: &syn::Signature, expected: &str) -> syn::Result<String> {
    let Some(FnArg::Typed(pt)) = arg else {
        return err(sig, format!("missing parameter `{expected}`"));
    };
    match (&*pt.pat, &*pt.ty) {
        (Pat::Ident(id), syn::Type::Reference(r)) if id.ident == expected => {
            let ty = &r.elem;
            Ok(quote::quote!(#ty).to_string().replace(' ', ""))
        }
        _ => err(pt, format!("expected `{expected}: &Type`")),
    }
}

struct Ctx {
    /// Nesting of `.apply(..)` (styles applying styles).
    apply_depth: std::cell::Cell<usize>,
    /// Next `ui.confirm(..)` id.
    confirms: std::cell::Cell<usize>,
    /// Closure parameters of the enclosing `list(..)` rows, innermost last.
    rows: std::cell::RefCell<Vec<String>>,
    title: Option<StrExpr>,
    states: Vec<StateDecl>,
    scroll_refs: Vec<String>,
    /// `Some` inside a component: its parameters (no `vm`, no `ui`).
    params: Option<Vec<Param>>,
}

impl Ctx {
    fn is_state(&self, name: &str) -> bool {
        self.states.iter().any(|s| s.name == name)
    }

    fn param(&self, name: &str) -> Option<ParamKind> {
        self.params
            .as_ref()?
            .iter()
            .find(|p| p.name == name)
            .map(|p| p.kind)
    }

    fn in_component(&self) -> bool {
        self.params.is_some()
    }

    fn parse_let(&mut self, stmt: &Stmt) -> syn::Result<()> {
        let Stmt::Local(local) = stmt else {
            return err(
                stmt,
                format!(
                    "only `let x = ui.state(<literal>);` or `let x = ui.scroll_ref();` is allowed before the view expression; {HINT}"
                ),
            );
        };
        let Pat::Ident(id) = &local.pat else {
            return err(&local.pat, "expected a simple name");
        };
        let Some(init) = &local.init else {
            return err(local, "state needs an initial value");
        };
        let Expr::MethodCall(mc) = &*init.expr else {
            return err(
                &init.expr,
                format!("only `ui.state(<literal>)` is allowed here; {HINT}"),
            );
        };
        if mc.method == "scroll_ref" && is_ident(&mc.receiver, "ui") && mc.args.is_empty() {
            self.scroll_refs.push(id.ident.to_string());
            return Ok(());
        }
        if mc.method != "state" || !is_ident(&mc.receiver, "ui") || mc.args.len() != 1 {
            return err(
                mc,
                format!("only `ui.state(<literal>)` is allowed here; {HINT}"),
            );
        }
        let lit = literal(&mc.args[0])?;
        self.states.push(StateDecl {
            name: id.ident.to_string(),
            init: lit,
        });
        Ok(())
    }

    fn node(&self, e: &Expr) -> syn::Result<Node> {
        match e {
            Expr::Macro(m) => self.container(m),
            Expr::Call(call) => {
                let f = path_name(&call.func)
                    .ok_or_else(|| syn::Error::new(call.func.span(), "unknown component"))?;
                let args: Vec<&Expr> = call.args.iter().collect();
                match (f.as_str(), args.as_slice()) {
                    ("text", [a]) => Ok(Node::Text {
                        text: self.str_expr(a)?,
                        style: TextStyle::Body,
                        font: None,
                        color: None,
                        heading: false,
                        opts: TextOpts::default(),
                        mods: Mods::default(),
                    }),
                    ("button", [a]) => Ok(Node::Button {
                        label: self.str_expr(a)?,
                        press: Press::default(),
                        mods: Mods::default(),
                    }),
                    ("pressable", [a]) => Ok(Node::Pressable {
                        child: Box::new(self.node(a)?),
                        press: Press::default(),
                        mods: Mods::default(),
                    }),
                    ("scroll", [a]) => Ok(Node::Scroll {
                        child: Box::new(self.node(a)?),
                        props: Box::default(),
                        mods: Mods::default(),
                    }),
                    ("modal", [c, v, h]) => Ok(Node::Modal {
                        cond: self.bool_expr(c)?,
                        child: Box::new(self.node(v)?),
                        on_dismiss: self.handler(h)?,
                    }),
                    ("show_if", [c, v]) => Ok(Node::Visible {
                        cond: self.bool_expr(c)?,
                        child: Box::new(self.node(v)?),
                        transition: Transition::Fade,
                        anim: Anim::EaseInOut(250.0),
                    }),
                    ("image", [a]) => Ok(Node::Image {
                        src: ImageSrc::Url(self.str_expr(a)?),
                        resize: Resize::Cover,
                        tint: None,
                        mods: Mods::default(),
                    }),
                    ("asset_image", [a]) => {
                        let name = match a {
                            Expr::Lit(syn::ExprLit {
                                lit: Lit::Str(s), ..
                            }) => s.value(),
                            // A name from the view model.
                            _ => {
                                return Ok(Node::Image {
                                    src: ImageSrc::AssetNamed(self.str_expr(a)?),
                                    resize: Resize::Cover,
                                    tint: None,
                                    mods: Mods::default(),
                                });
                            }
                        };
                        if name.is_empty()
                            || !name
                                .chars()
                                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                            || name.starts_with(|c: char| c.is_ascii_digit())
                        {
                            return err(
                                a,
                                "asset names use lowercase letters, digits and `_` and start with a letter (Android resource rules)",
                            );
                        }
                        Ok(Node::Image {
                            src: ImageSrc::Asset {
                                name,
                                span: a.span(),
                            },
                            resize: Resize::Cover,
                            tint: None,
                            mods: Mods::default(),
                        })
                    }
                    ("spinner", []) => Ok(Node::Spinner { tint: None, mods: Mods::default() }),
                    ("progress_bar", [a]) => Ok(Node::Progress {
                        value: self.num_ref(a)?,
                        tint: None,
                        span: a.span(),
                        mods: Mods::default(),
                    }),
                    ("input", [a]) => Ok(Node::Input {
                        value: self.str_expr(a)?,
                        props: Box::default(),
                        mods: Mods::default(),
                    }),
                    (kind @ ("list" | "each"), [items, row]) => {
                        let Expr::Closure(c) = row else {
                            return err(row, "expected a row closure: `|row| view`");
                        };
                        let name = match c.inputs.iter().collect::<Vec<_>>().as_slice() {
                            [Pat::Ident(i)] => i.ident.to_string(),
                            [Pat::Type(t)] => match &*t.pat {
                                Pat::Ident(i) => i.ident.to_string(),
                                other => return err(other, "expected a simple name"),
                            },
                            _ => {
                                return err(c, "the row closure takes one parameter: `|row| view`");
                            }
                        };
                        let items = self.vm_path(items)?;
                        self.rows.borrow_mut().push(name.clone());
                        let body = self.node(&c.body);
                        self.rows.borrow_mut().pop();
                        Ok(Node::List {
                            items,
                            row: name,
                            body: Box::new(body?),
                            props: Box::new(ListProps { each: kind == "each", ..ListProps::default() }),
                            mods: Mods::default(),
                        })
                    }
                    ("section_list", [sections, rows, header, row]) => {
                        let param = |e: &Expr, what: &str| -> syn::Result<(String, Expr)> {
                            let Expr::Closure(c) = e else {
                                return err(e, format!("expected a closure: `{what}`"));
                            };
                            match c.inputs.iter().collect::<Vec<_>>().as_slice() {
                                [Pat::Ident(i)] => Ok((i.ident.to_string(), (*c.body).clone())),
                                [Pat::Type(t)] => match &*t.pat {
                                    Pat::Ident(i) => Ok((i.ident.to_string(), (*c.body).clone())),
                                    other => err(other, "expected a simple name"),
                                },
                                _ => err(c, format!("the closure takes one parameter: `{what}`")),
                            }
                        };
                        let (sv, rows_body) = param(rows, "|section| &section.items")?;
                        let (hv, header_body) = param(header, "|section| view")?;
                        let (rv, row_body) = param(row, "|row| view")?;
                        let items = self.vm_path(sections)?;
                        self.rows.borrow_mut().push(sv.clone());
                        let rows_path = self.vm_path(&rows_body);
                        self.rows.borrow_mut().pop();
                        let rows_path = rows_path?;
                        if rows_path.first().map(String::as_str) != Some(format!("@{sv}").as_str()) {
                            return err(rows, "expected the section's rows: `|section| &section.items`");
                        }
                        // The header and the rows closure name the section alike.
                        let rows_path: Vec<String> =
                            std::iter::once(format!("@{hv}")).chain(rows_path[1..].iter().cloned()).collect();
                        self.rows.borrow_mut().push(hv.clone());
                        let head = self.node(&header_body);
                        self.rows.borrow_mut().pop();
                        self.rows.borrow_mut().push(rv.clone());
                        let body = self.node(&row_body);
                        self.rows.borrow_mut().pop();
                        Ok(Node::List {
                            items,
                            row: rv,
                            body: Box::new(body?),
                            props: Box::new(ListProps {
                                sections: Some(Box::new(Sections { var: hv, rows: rows_path, header: Box::new(head?) })),
                                ..ListProps::default()
                            }),
                            mods: Mods::default(),
                        })
                    }
                    ("empty", []) => Ok(Node::Empty),
                    (
                        "text" | "button" | "pressable" | "scroll" | "list" | "each" | "section_list" | "input" | "image"
                        | "asset_image" | "show_if" | "empty" | "progress_bar" | "spinner",
                        _,
                    ) => err(call, format!("wrong number of arguments for `{f}`")),
                    // `deck(vm, ui)`: a fragment of this screen's view model.
                    (_, [Expr::Path(a), Expr::Path(b)]) if a.path.is_ident("vm") && b.path.is_ident("ui") => {
                        Ok(Node::Fragment { name: f, span: call.func.span() })
                    }
                    // Anything else is a `#[rn::component]` call: rustc checks that it exists and
                    // that the arguments have the right types; `realnative check` checks the attribute.
                    _ => Ok(Node::Component {
                        name: f,
                        args: args
                            .iter()
                            .map(|a| self.arg(a))
                            .collect::<syn::Result<_>>()?,
                        span: call.func.span(),
                        mods: Mods::default(),
                    }),
                }
            }
            Expr::MethodCall(mc) => {
                let mut base = self.node(&mc.receiver)?;
                self.modifier(&mut base, mc)?;
                Ok(base)
            }
            Expr::If(i) => {
                let cond = self.bool_expr(&i.cond)?;
                let then = self.block_node(&i.then_branch)?;
                let otherwise = match &i.else_branch {
                    Some((_, e)) => match &**e {
                        Expr::Block(b) => self.block_node(&b.block)?,
                        other => self.node(other)?,
                    },
                    None => return err(i, "`if` in a view needs an `else` branch (use `empty()`)"),
                };
                Ok(Node::If {
                    cond,
                    then: Box::new(then),
                    otherwise: Box::new(otherwise),
                })
            }
            Expr::Paren(p) => self.node(&p.expr),
            Expr::Block(b) => self.block_node(&b.block),
            other => err(other, format!("this expression is {HINT}")),
        }
    }

    /// A handler for a touch gesture: `ui.send(..)`, navigation, visual state; not `send_with`.
    fn press_handler(&self, a: &Expr) -> syn::Result<Handler> {
        let h = self.handler(a)?;
        if matches!(h, Handler::SendWith { .. }) {
            return err(
                a,
                "`ui.send_with(..)` is for events that carry data (scroll events); use `ui.send(..)`",
            );
        }
        Ok(h)
    }

    fn modifier(&self, base: &mut Node, mc: &syn::ExprMethodCall) -> syn::Result<()> {
        let m = mc.method.to_string();
        let args: Vec<&Expr> = mc.args.iter().collect();
        let bad = || {
            err(
                &mc.method,
                format!("modifier `.{m}()` is not supported on this component"),
            )
        };
        // `.apply(style)`: the style's modifiers, in order, as if written here.
        if m == "apply" {
            let [a] = args.as_slice() else {
                return err(mc, "expected `.apply(style_function)`");
            };
            let Some(style) = theme::style(a)? else {
                return Ok(());
            };
            let depth = self.apply_depth.get();
            if depth > 16 {
                return err(a, "styles apply each other in a cycle");
            }
            self.apply_depth.set(depth + 1);
            let mut chain = vec![];
            let mut cur = &style.body;
            while let Expr::MethodCall(inner) = cur {
                chain.push(inner);
                cur = &inner.receiver;
            }
            let r = chain
                .iter()
                .rev()
                .try_for_each(|inner| self.modifier(base, inner));
            self.apply_depth.set(depth);
            return r;
        }
        // Component-specific modifiers first.
        match (m.as_str(), &mut *base, args.as_slice()) {
            ("transition", Node::Visible { transition, .. }, [a]) => {
                *transition = parse_transition(a)?;
                return Ok(());
            }
            ("animation", Node::Visible { anim, .. }, [a]) => {
                *anim = parse_anim(a)?;
                return Ok(());
            }
            ("gap" | "spacing", Node::Flex { gap, .. }, [a]) => {
                *gap = float(a)?;
                return Ok(());
            }
            ("justify", Node::Flex { justify, .. }, [a]) => {
                *justify = enum_arg(
                    a,
                    "Justify",
                    &[
                        ("Start", Justify::Start),
                        ("Center", Justify::Center),
                        ("End", Justify::End),
                        ("SpaceBetween", Justify::SpaceBetween),
                        ("SpaceAround", Justify::SpaceAround),
                        ("SpaceEvenly", Justify::SpaceEvenly),
                    ],
                )?;
                return Ok(());
            }
            ("align", Node::Flex { align, .. }, [a]) => {
                *align = Some(enum_arg(
                    a,
                    "Align",
                    &[
                        ("Start", Align::Start),
                        ("Center", Align::Center),
                        ("End", Align::End),
                        ("Stretch", Align::Stretch),
                        ("Baseline", Align::Baseline),
                    ],
                )?);
                return Ok(());
            }
            ("resize", Node::Image { resize, .. }, [a]) => {
                *resize = enum_arg(
                    a,
                    "Resize",
                    &[
                        ("Cover", Resize::Cover),
                        ("Contain", Resize::Contain),
                        ("Stretch", Resize::Stretch),
                    ],
                )?;
                return Ok(());
            }
            ("tint", Node::Image { tint, .. } | Node::Progress { tint, .. } | Node::Spinner { tint, .. }, [a]) => {
                *tint = Some(rgb(a)?);
                return Ok(());
            }
            ("placeholder", Node::Input { props, .. }, [a]) => {
                props.placeholder = Some(self.str_expr(a)?);
                return Ok(());
            }
            ("on_change", Node::Input { props, .. }, [a]) => {
                let h = self.handler(a)?;
                if !matches!(h, Handler::SendWith { .. }) {
                    return err(
                        a,
                        "`on_change` sends the new text: `ui.send_with(Event::Changed)` where `Changed(String)`",
                    );
                }
                props.on_change = Some(h);
                return Ok(());
            }
            (k @ ("on_submit" | "on_focus" | "on_blur"), Node::Input { props, .. }, [a]) => {
                let h = Some(self.plain_handler(a, k)?);
                match k {
                    "on_submit" => props.on_submit = h,
                    "on_focus" => props.on_focus = h,
                    _ => props.on_blur = h,
                }
                return Ok(());
            }
            ("keyboard", Node::Input { props, .. }, [a]) => {
                props.keyboard = enum_arg(
                    a,
                    "Keyboard",
                    &[
                        ("Default", Keyboard::Default),
                        ("Email", Keyboard::Email),
                        ("Number", Keyboard::Number),
                        ("Decimal", Keyboard::Decimal),
                        ("Phone", Keyboard::Phone),
                        ("Url", Keyboard::Url),
                    ],
                )?;
                return Ok(());
            }
            ("capitalize", Node::Input { props, .. }, [a]) => {
                props.capitalize = enum_arg(
                    a,
                    "Capitalize",
                    &[
                        ("None", Capitalize::None),
                        ("Words", Capitalize::Words),
                        ("Sentences", Capitalize::Sentences),
                        ("Characters", Capitalize::Characters),
                    ],
                )?;
                return Ok(());
            }
            ("return_key", Node::Input { props, .. }, [a]) => {
                props.return_key = enum_arg(
                    a,
                    "ReturnKey",
                    &[
                        ("Default", ReturnKey::Default),
                        ("Done", ReturnKey::Done),
                        ("Go", ReturnKey::Go),
                        ("Next", ReturnKey::Next),
                        ("Search", ReturnKey::Search),
                        ("Send", ReturnKey::Send),
                    ],
                )?;
                return Ok(());
            }
            ("autocorrect", Node::Input { props, .. }, [a]) => {
                props.autocorrect = Some(bool_lit(a)?);
                return Ok(());
            }
            ("secure", Node::Input { props, .. }, []) => {
                if props.multiline {
                    return err(&mc.method, "a secure field is single-line");
                }
                props.secure = true;
                return Ok(());
            }
            ("multiline", Node::Input { props, .. }, []) => {
                if props.secure {
                    return err(&mc.method, "a secure field is single-line");
                }
                props.multiline = true;
                return Ok(());
            }
            ("max_length", Node::Input { props, .. }, [a]) => {
                let n = float(a)?;
                if n < 1.0 || n.fract() != 0.0 {
                    return err(a, "expected a whole number >= 1");
                }
                props.max_length = Some(n as u32);
                return Ok(());
            }
            ("enabled", Node::Input { props, .. }, [a]) => {
                props.enabled = Some(self.bool_expr(a)?);
                return Ok(());
            }
            ("font", Node::Input { props, .. }, [a]) => {
                props.font = match theme::token(a, "font")? {
                    Some(Token::Font(f)) => Some(f),
                    Some(_) => return err(a, "an input's font is a theme `Font` constant"),
                    // Macro mode: constants are resolved by the CLI.
                    None if matches!(a, Expr::Path(_)) => None,
                    None => return err(a, "an input's font is a theme `Font` constant"),
                };
                return Ok(());
            }
            ("color", Node::Input { props, .. }, [a]) => {
                props.color = Some(rgb(a)?);
                return Ok(());
            }
            ("placeholder_color", Node::Input { props, .. }, [a]) => {
                props.placeholder_color = Some(rgb(a)?);
                return Ok(());
            }
            ("plain", Node::Input { props, .. }, []) => {
                props.plain = true;
                return Ok(());
            }
            ("auto_focus", Node::Input { props, .. }, []) => {
                props.auto_focus = true;
                return Ok(());
            }
            ("rows", Node::List { props, .. }, [a]) => {
                if !props.horizontal {
                    return err(&mc.method, "`rows` is for a horizontal `list(..)`: put it after `.horizontal()` (a vertical grid takes `.columns(n)`)");
                }
                if props.each {
                    return err(&mc.method, "`rows` is for `list(..)`");
                }
                let n = float(a)?;
                if n < 1.0 || n.fract() != 0.0 || n > 12.0 {
                    return err(a, "expected a whole number of rows from 1 to 12");
                }
                props.columns = n as u32;
                return Ok(());
            }
            ("sticky_headers", Node::List { props, .. }, [a]) => {
                if props.sections.is_none() {
                    return err(&mc.method, "`sticky_headers` is for `section_list(..)`");
                }
                props.sticky_headers = bool_lit(a)?;
                return Ok(());
            }
            (
                ev @ ("on_scroll"
                | "on_scroll_begin_drag"
                | "on_scroll_end_drag"
                | "on_momentum_scroll_begin"
                | "on_momentum_scroll_end"
                | "on_content_size_change"),
                Node::List { props, .. },
                [a],
            ) => {
                if props.each {
                    return err(&mc.method, format!("`{ev}` is for `list(..)`; `each` rows scroll with the enclosing `scroll(..)`"));
                }
                let h = Some(self.handler(a)?);
                let sp = &mut props.scroll;
                match ev {
                    "on_scroll" => sp.on_scroll = h,
                    "on_scroll_begin_drag" => sp.on_begin_drag = h,
                    "on_scroll_end_drag" => sp.on_end_drag = h,
                    "on_momentum_scroll_begin" => sp.on_momentum_begin = h,
                    "on_momentum_scroll_end" => sp.on_momentum_end = h,
                    _ => sp.on_content_size_change = h,
                }
                return Ok(());
            }
            ("scroll_event_throttle", Node::List { props, .. }, [a]) => {
                props.scroll.throttle_ms = float(a)?;
                if props.scroll.throttle_ms < MIN_SCROLL_THROTTLE_MS {
                    return err(
                        a,
                        format!(
                            "scroll_event_throttle must be at least {MIN_SCROLL_THROTTLE_MS} ms: scroll offsets do not cross into app logic every frame"
                        ),
                    );
                }
                return Ok(());
            }
            ("scroll_ref", Node::List { props, .. }, [a]) => {
                if props.each {
                    return err(&mc.method, "`scroll_ref` is for `list(..)`; put it on the enclosing `scroll(..)`");
                }
                let inner = match a {
                    Expr::Reference(r) => &*r.expr,
                    other => other,
                };
                match ident_of(inner) {
                    Some(n) if self.scroll_refs.contains(&n) => props.scroll.scroll_ref = Some(n),
                    _ => return err(a, "expected a `let x = ui.scroll_ref();` handle"),
                }
                return Ok(());
            }
            ("scroll_enabled", Node::List { props, .. }, [a]) => {
                props.scroll.enabled = Some(self.bool_expr(a)?);
                return Ok(());
            }
            ("on_viewable_items_changed", Node::List { props, .. }, [a]) => {
                if props.each || props.sections.is_some() {
                    return err(&mc.method, "`on_viewable_items_changed` is for `list(..)`");
                }
                let h = self.handler(a)?;
                if !matches!(h, Handler::SendWith { .. }) {
                    return err(a, "expected `ui.send_with(Event::Seen)`: `Seen` carries a record with `first: i64, last: i64`");
                }
                props.on_viewable = Some(h);
                return Ok(());
            }
            ("item_visible_percent_threshold", Node::List { props, .. }, [a]) => {
                let v = float(a)?;
                if !(0.0..=100.0).contains(&v) {
                    return err(a, "a percent from 0 to 100");
                }
                props.viewable_percent = v;
                return Ok(());
            }
            ("initial_scroll_index", Node::List { props, .. }, [a]) => {
                if props.each || props.sections.is_some() {
                    return err(&mc.method, "`initial_scroll_index` is for `list(..)`");
                }
                let v = float(a)?;
                if v < 0.0 || v.fract() != 0.0 {
                    return err(a, "expected a row index: a whole number");
                }
                props.initial_index = Some(v as u32);
                return Ok(());
            }
            ("maintain_visible_content_position", Node::List { props, .. }, []) => {
                if props.each {
                    return err(&mc.method, "`maintain_visible_content_position` is for `list(..)`");
                }
                props.maintain_position = true;
                return Ok(());
            }
            ("autoscroll_to_top_threshold", Node::List { props, .. }, [a]) => {
                if !props.maintain_position {
                    return err(&mc.method, "put `.maintain_visible_content_position()` before `autoscroll_to_top_threshold`");
                }
                let v = float(a)?;
                if v < 0.0 {
                    return err(a, "a distance must not be negative");
                }
                props.autoscroll_threshold = Some(v);
                return Ok(());
            }
            ("columns", Node::List { props, .. }, [a]) => {
                if props.horizontal {
                    return err(&mc.method, "a horizontal grid takes `.rows(n)`; `columns` is for a vertical `list(..)`");
                }
                if props.each || props.on_reorder.is_some() || props.sections.is_some() {
                    return err(&mc.method, "`columns` is for a vertical `list(..)` without `on_reorder`");
                }
                let n = float(a)?;
                if n < 1.0 || n.fract() != 0.0 || n > 12.0 {
                    return err(a, "expected a whole number of columns from 1 to 12");
                }
                props.columns = n as u32;
                return Ok(());
            }
            (k @ ("column_gap" | "row_gap"), Node::List { props, .. }, [a]) => {
                if props.columns < 2 {
                    return err(&mc.method, "gaps are for a grid: put `.columns(n)` before them");
                }
                let v = float(a)?;
                if v < 0.0 {
                    return err(a, "a gap must not be negative");
                }
                if k == "column_gap" {
                    props.column_gap = v;
                } else {
                    props.row_gap = v;
                }
                return Ok(());
            }
            ("inverted", Node::List { props, .. }, []) => {
                if props.each {
                    return err(&mc.method, "`inverted` is for `list(..)`; `each` rows follow the stack");
                }
                if props.sections.is_some() {
                    return err(&mc.method, "a `section_list(..)` cannot be inverted");
                }
                props.inverted = true;
                return Ok(());
            }
            ("horizontal", Node::List { props, .. }, []) => {
                if props.on_refresh.is_some() {
                    return err(&mc.method, "pull to refresh is for vertical lists");
                }
                if props.columns > 1 {
                    return err(&mc.method, "a grid with `columns` scrolls vertically; for a horizontal grid put `.rows(n)` after `.horizontal()`");
                }
                if props.sections.is_some() {
                    return err(&mc.method, "a `section_list(..)` scrolls vertically");
                }
                props.horizontal = true;
                return Ok(());
            }
            ("shows_indicators", Node::List { props, .. }, [a]) => {
                props.indicators = bool_lit(a)?;
                return Ok(());
            }
            (k @ ("header" | "footer" | "empty" | "separator"), Node::List { props, .. }, [a]) => {
                let n = Some(Box::new(self.node(a)?));
                match k {
                    "header" => props.header = n,
                    "footer" => props.footer = n,
                    "empty" => props.empty = n,
                    _ => props.separator = n,
                }
                return Ok(());
            }
            ("content_padding", Node::List { props, .. }, a) if a.len() == 1 || a.len() == 4 => {
                let v: Vec<f64> = a.iter().map(|x| float(x)).collect::<syn::Result<_>>()?;
                if v.iter().any(|x| *x < 0.0) {
                    return err(&mc.method, "padding must not be negative");
                }
                props.content_padding = Some(if v.len() == 1 {
                    Insets {
                        top: v[0],
                        left: v[0],
                        bottom: v[0],
                        right: v[0],
                    }
                } else {
                    Insets {
                        top: v[0],
                        left: v[1],
                        bottom: v[2],
                        right: v[3],
                    }
                });
                return Ok(());
            }
            (k @ ("content_padding_h" | "content_padding_v"), Node::List { props, .. }, [a]) => {
                let v = float(a)?;
                if v < 0.0 {
                    return err(a, "padding must not be negative");
                }
                let p = props.content_padding.get_or_insert(Insets { top: 0.0, left: 0.0, bottom: 0.0, right: 0.0 });
                if k == "content_padding_h" {
                    (p.left, p.right) = (v, v);
                } else {
                    (p.top, p.bottom) = (v, v);
                }
                return Ok(());
            }
            ("on_refresh", Node::List { props, .. }, [a]) => {
                if props.horizontal {
                    return err(a, "pull to refresh is for vertical lists");
                }
                props.on_refresh = Some(self.plain_handler(a, "on_refresh")?);
                return Ok(());
            }
            ("refreshing", Node::List { props, .. }, [a]) => {
                props.refreshing = Some(self.bool_expr(a)?);
                return Ok(());
            }
            ("refresh_tint", Node::List { props, .. }, [a]) => {
                props.refresh_tint = Some(rgb(a)?);
                return Ok(());
            }
            ("on_reorder", Node::List { props, .. }, [a]) => {
                if props.each || props.horizontal || props.inverted || props.columns > 1 || props.sections.is_some() {
                    return err(&mc.method, "`on_reorder` is for a vertical `list(..)`");
                }
                let h = self.handler(a)?;
                if !matches!(h, Handler::SendWith { .. }) {
                    return err(a, "expected `ui.send_with(Event::Moved)`: `Moved` carries a record with `from: i64, to: i64`");
                }
                props.on_reorder = Some(h);
                return Ok(());
            }
            ("on_end_reached", Node::List { props, .. }, [a]) => {
                props.on_end_reached = Some(self.plain_handler(a, "on_end_reached")?);
                return Ok(());
            }
            ("end_reached_threshold", Node::List { props, .. }, [a]) => {
                let t = float(a)?;
                if t < 0.0 {
                    return err(a, "the threshold must not be negative");
                }
                props.end_threshold = t;
                return Ok(());
            }
            ("horizontal", Node::Scroll { props, .. }, []) => {
                if props.on_refresh.is_some() {
                    return err(&mc.method, "pull to refresh is for vertical scroll views");
                }
                props.horizontal = true;
                return Ok(());
            }
            ("paging", Node::Scroll { props, .. }, []) => {
                props.paging = true;
                return Ok(());
            }
            ("shows_indicators", Node::Scroll { props, .. }, [a]) => {
                props.indicators = match a {
                    Expr::Lit(syn::ExprLit {
                        lit: Lit::Bool(b), ..
                    }) => b.value,
                    _ => return err(a, "expected `true` or `false`"),
                };
                return Ok(());
            }
            ("scroll_enabled", Node::Scroll { props, .. }, [a]) => {
                props.enabled = Some(self.bool_expr(a)?);
                return Ok(());
            }
            (
                ev @ ("on_scroll"
                | "on_scroll_begin_drag"
                | "on_scroll_end_drag"
                | "on_momentum_scroll_begin"
                | "on_momentum_scroll_end"
                | "on_content_size_change"),
                Node::Scroll { props, .. },
                [a],
            ) => {
                let h = Some(self.handler(a)?);
                match ev {
                    "on_scroll" => props.on_scroll = h,
                    "on_scroll_begin_drag" => props.on_begin_drag = h,
                    "on_scroll_end_drag" => props.on_end_drag = h,
                    "on_momentum_scroll_begin" => props.on_momentum_begin = h,
                    "on_momentum_scroll_end" => props.on_momentum_end = h,
                    _ => props.on_content_size_change = h,
                }
                return Ok(());
            }
            ("scroll_event_throttle", Node::Scroll { props, .. }, [a]) => {
                props.throttle_ms = float(a)?;
                if props.throttle_ms < MIN_SCROLL_THROTTLE_MS {
                    return err(
                        a,
                        format!(
                            "scroll_event_throttle must be at least {MIN_SCROLL_THROTTLE_MS} ms: scroll offsets do not cross into app logic every frame"
                        ),
                    );
                }
                return Ok(());
            }
            ("scroll_ref", Node::Scroll { props, .. }, [a]) => {
                let inner = match a {
                    Expr::Reference(r) => &*r.expr,
                    other => other,
                };
                match ident_of(inner) {
                    Some(n) if self.scroll_refs.contains(&n) => props.scroll_ref = Some(n),
                    _ => return err(a, "expected a `let x = ui.scroll_ref();` handle"),
                }
                return Ok(());
            }
            ("snap_to_interval", Node::Scroll { props, .. }, [a]) => {
                let v = float(a)?;
                if v <= 0.0 {
                    return err(a, "snap_to_interval must be greater than 0");
                }
                props.snap = Some(SnapPoints::Interval(v));
                return Ok(());
            }
            ("snap_to_offsets", Node::Scroll { props, .. }, [a]) => {
                let inner = match a {
                    Expr::Reference(r) => &*r.expr,
                    other => other,
                };
                let Expr::Array(arr) = inner else {
                    return err(a, "expected a list of numbers: `&[0.0, 250.0, 400.0]`");
                };
                let mut v = arr
                    .elems
                    .iter()
                    .map(float)
                    .collect::<syn::Result<Vec<_>>>()?;
                if v.is_empty() {
                    return err(a, "snap_to_offsets needs at least one offset");
                }
                v.sort_by(f64::total_cmp);
                props.snap = Some(SnapPoints::Offsets(v));
                return Ok(());
            }
            ("snap_to_alignment", Node::Scroll { props, .. }, [a]) => {
                props.snap_align = enum_arg(
                    a,
                    "SnapAlign",
                    &[
                        ("Start", SnapAlign::Start),
                        ("Center", SnapAlign::Center),
                        ("End", SnapAlign::End),
                    ],
                )?;
                return Ok(());
            }
            ("snap_to_start", Node::Scroll { props, .. }, [a]) => {
                props.snap_to_start = bool_lit(a)?;
                return Ok(());
            }
            ("snap_to_end", Node::Scroll { props, .. }, [a]) => {
                props.snap_to_end = bool_lit(a)?;
                return Ok(());
            }
            ("on_refresh", Node::Scroll { props, .. }, [a]) => {
                if props.horizontal {
                    return err(a, "pull to refresh is for vertical scroll views");
                }
                let h = self.handler(a)?;
                if matches!(h, Handler::SendWith { .. }) {
                    return err(a, "`on_refresh` carries no data; use `ui.send(..)`");
                }
                props.on_refresh = Some(h);
                return Ok(());
            }
            ("refreshing", Node::Scroll { props, .. }, [a]) => {
                props.refreshing = Some(self.bool_expr(a)?);
                return Ok(());
            }
            ("refresh_tint", Node::Scroll { props, .. }, [a]) => {
                props.refresh_tint = Some(rgb(a)?);
                return Ok(());
            }
            ("refresh_title", Node::Scroll { props, .. }, [a]) => {
                props.refresh_title = Some(self.str_expr(a)?);
                return Ok(());
            }
            ("refresh_enabled", Node::Scroll { props, .. }, [a]) => {
                props.refresh_enabled = Some(self.bool_expr(a)?);
                return Ok(());
            }
            ("disable_interval_momentum", Node::Scroll { props, .. }, []) => {
                props.disable_interval_momentum = true;
                return Ok(());
            }
            ("deceleration_rate", Node::Scroll { props, .. }, [a]) => {
                props.deceleration = Some(deceleration(a)?);
                return Ok(());
            }
            (
                "content_inset" | "scroll_indicator_insets",
                Node::Scroll { props, .. },
                [t, l, b, r],
            ) => {
                let mut v = [0.0; 4];
                for (slot, a) in v.iter_mut().zip([t, l, b, r]) {
                    *slot = float(a)?;
                    if *slot < 0.0 {
                        return err(a, "insets must not be negative");
                    }
                }
                let insets = Insets {
                    top: v[0],
                    left: v[1],
                    bottom: v[2],
                    right: v[3],
                };
                if m == "content_inset" {
                    props.content_inset = Some(insets);
                } else {
                    props.indicator_insets = Some(insets);
                }
                return Ok(());
            }
            ("bounces", Node::Scroll { props, .. }, [a]) => {
                props.bounces = Some(bool_lit(a)?);
                return Ok(());
            }
            ("always_bounce", Node::Scroll { props, .. }, [a]) => {
                props.always_bounce = Some(bool_lit(a)?);
                return Ok(());
            }
            ("center_content", Node::Scroll { props, .. }, []) => {
                props.center_content = true;
                return Ok(());
            }
            ("content_offset", Node::Scroll { props, .. }, [x, y]) => {
                props.content_offset = Some((float(x)?, float(y)?));
                return Ok(());
            }
            ("wrap", Node::Flex { wrap, .. }, []) => {
                *wrap = true;
                return Ok(());
            }
            ("style", Node::Text { style, .. }, [a]) => {
                *style = enum_arg(
                    a,
                    "TextStyle",
                    &[
                        ("Title", TextStyle::Title),
                        ("Headline", TextStyle::Headline),
                        ("Body", TextStyle::Body),
                        ("Caption", TextStyle::Caption),
                        ("Button", TextStyle::Button),
                    ],
                )?;
                return Ok(());
            }
            ("font", Node::Text { font, .. }, [a]) => {
                *font = match theme::token(a, "font")? {
                    Some(Token::Font(f)) => Some(f),
                    Some(_) => return err(a, "this theme constant is not a `Font`"),
                    None => None,
                };
                return Ok(());
            }
            ("color", Node::Text { color, .. }, [a]) => {
                *color = Some(rgb(a)?);
                return Ok(());
            }
            ("heading", Node::Text { heading, .. }, []) => {
                *heading = true;
                return Ok(());
            }
            ("max_lines", Node::Text { opts, .. }, [a]) => {
                let n = float(a)?;
                if n < 1.0 || n.fract() != 0.0 {
                    return err(a, "`max_lines` is a whole number of lines, at least 1");
                }
                opts.max_lines = Some(n as u32);
                return Ok(());
            }
            ("adjusts_font_size_to_fit", Node::Text { opts, .. }, []) => {
                opts.fit = true;
                return Ok(());
            }
            ("minimum_font_scale", Node::Text { opts, .. }, [a]) => {
                let v = float(a)?;
                if !(v > 0.0 && v <= 1.0) {
                    return err(a, "`minimum_font_scale` is a fraction of the font size, above 0 and at most 1");
                }
                opts.min_font_scale = Some(v);
                return Ok(());
            }
            ("uppercase", Node::Text { opts, .. }, []) => {
                opts.uppercase = true;
                return Ok(());
            }
            ("markdown", Node::Text { opts, .. }, []) => {
                opts.markdown = true;
                return Ok(());
            }
            ("text_align", Node::Text { opts, .. }, [a]) => {
                opts.align = Some(match last_segment(a).as_deref() {
                    Some("Leading") => TextAlign::Leading,
                    Some("Center") => TextAlign::Center,
                    Some("Trailing") => TextAlign::Trailing,
                    _ => return err(a, "expected `TextAlign::Leading`, `TextAlign::Center` or `TextAlign::Trailing`"),
                });
                return Ok(());
            }
            ("underline", Node::Text { opts, .. }, []) => {
                opts.underline = true;
                return Ok(());
            }
            ("strikethrough", Node::Text { opts, .. }, []) => {
                opts.strikethrough = true;
                return Ok(());
            }
            ("keyboard_persists_taps", Node::Scroll { props, .. }, []) => {
                props.keyboard.persist_taps = true;
                return Ok(());
            }
            ("keyboard_persists_taps", Node::List { props, .. }, []) if !props.each => {
                props.keyboard.persist_taps = true;
                return Ok(());
            }
            ("keyboard_dismiss", Node::Scroll { props, .. }, [a]) => {
                props.keyboard.dismiss = keyboard_dismiss(a)?;
                return Ok(());
            }
            ("keyboard_dismiss", Node::List { props, .. }, [a]) if !props.each => {
                props.keyboard.dismiss = keyboard_dismiss(a)?;
                return Ok(());
            }
            ("letter_spacing", Node::Text { opts, .. }, [a]) => {
                opts.letter_spacing = Some(float(a)?);
                return Ok(());
            }
            ("enabled", Node::Button { press, .. } | Node::Pressable { press, .. }, [a]) => {
                press.enabled = Some(self.bool_expr(a)?);
                return Ok(());
            }
            ("on_long_press", Node::Button { press, .. } | Node::Pressable { press, .. }, [a]) => {
                press.on_long_press = Some(self.press_handler(a)?);
                return Ok(());
            }
            ("on_press", Node::Button { press, .. } | Node::Pressable { press, .. }, [a]) => {
                let h = self.handler(a)?;
                if matches!(h, Handler::SendWith { .. }) {
                    return err(
                        a,
                        "`ui.send_with(..)` is for events that carry data (scroll events); use `ui.send(..)`",
                    );
                }
                press.on_press = Some(h);
                return Ok(());
            }
            ("hit_slop", Node::Button { press, .. } | Node::Pressable { press, .. }, [a]) => {
                press.hit_slop = float(a)?;
                if press.hit_slop < 0.0 {
                    return err(a, "hit_slop must not be negative");
                }
                return Ok(());
            }
            ("hit_shape", Node::Button { press, .. } | Node::Pressable { press, .. }, [a]) => {
                press.hit_shape = hit_shape(a)?;
                return Ok(());
            }
            (
                "pressed_opacity",
                Node::Button { press, .. } | Node::Pressable { press, .. },
                [a],
            ) => {
                let v = float(a)?;
                if !(0.0..=1.0).contains(&v) {
                    return err(a, "pressed_opacity must be between 0.0 and 1.0");
                }
                press.pressed_opacity = Some(v);
                return Ok(());
            }
            _ => {}
        }
        let Some(mods) = base.mods_mut() else {
            return bad();
        };
        match (m.as_str(), args.as_slice()) {
            ("flex", [a]) => mods.flex = Some(float(a)?),
            ("flex_shrink", [a]) => {
                let v = float(a)?;
                if v < 0.0 {
                    return err(a, "`flex_shrink` is a factor, at least 0");
                }
                mods.flex_shrink = Some(v);
            }
            ("width", [a]) => mods.width = Some(float(a)?),
            ("height", [a]) => mods.height = Some(float(a)?),
            ("padding", [a]) => {
                let v = float(a)?;
                (mods.padding_h, mods.padding_v) = (v, v);
            }
            ("padding_h", [a]) => mods.padding_h = float(a)?,
            ("padding_v", [a]) => mods.padding_v = float(a)?,
            ("background", [a]) => mods.background = Some(rgb(a)?),
            ("enabled", [a]) => mods.enabled = Some(self.bool_expr(a)?),
            ("tint", [a]) => mods.tint = Some(rgb(a)?),
            ("corner_radius", [a]) => mods.corner_radius = Some(float(a)?),
            ("align_self", [a]) => {
                mods.align_self = Some(enum_arg(
                    a,
                    "Align",
                    &[
                        ("Start", Align::Start),
                        ("Center", Align::Center),
                        ("End", Align::End),
                        ("Stretch", Align::Stretch),
                        ("Baseline", Align::Baseline),
                    ],
                )?)
            }
            ("corner_radii", [tl, tr, br, bl]) => {
                mods.corner_radii = Some([float(tl)?, float(tr)?, float(br)?, float(bl)?])
            }
            ("accessibility_label", [a]) => mods.a11y_label = Some(self.str_expr(a)?),
            ("accessibility_hidden", []) => mods.a11y_hidden = true,
            ("test_id", [a]) => mods.test_id = Some(self.str_expr(a)?),
            ("margin", [a]) => {
                let v = float(a)?;
                (mods.margin_h, mods.margin_v) = (v, v);
            }
            ("margin_h", [a]) => mods.margin_h = float(a)?,
            ("margin_v", [a]) => mods.margin_v = float(a)?,
            ("min_width", [a]) => mods.min_width = Some(non_negative(a)?),
            ("max_width", [a]) => mods.max_width = Some(non_negative(a)?),
            ("min_height", [a]) => mods.min_height = Some(non_negative(a)?),
            ("max_height", [a]) => mods.max_height = Some(non_negative(a)?),
            ("aspect_ratio", [a]) => {
                let r = float(a)?;
                if r <= 0.0 {
                    return err(a, "the aspect ratio (width / height) must be > 0");
                }
                mods.aspect_ratio = Some(r);
            }
            ("border", [w, c]) => mods.border = Some((non_negative(w)?, rgb(c)?)),
            ("clip", []) => mods.clip = true,
            ("opacity", [a]) => {
                let v = float(a)?;
                if !(0.0..=1.0).contains(&v) {
                    return err(a, "opacity must be between 0.0 and 1.0");
                }
                mods.opacity = Some(v);
            }
            ("shadow", [c, op, r, x, y]) => {
                let opacity = float(op)?;
                if !(0.0..=1.0).contains(&opacity) {
                    return err(op, "shadow opacity must be between 0.0 and 1.0");
                }
                mods.shadow = Some(Shadow {
                    color: rgb(c)?,
                    opacity,
                    radius: non_negative(r)?,
                    x: float(x)?,
                    y: float(y)?,
                });
            }
            ("gradient", [from, to]) => mods.gradient = Some((rgb(from)?, rgb(to)?, false)),
            ("gradient_horizontal", [from, to]) => {
                mods.gradient = Some((rgb(from)?, rgb(to)?, true))
            }
            ("offset", [x, y]) => mods.offset = Some((float(x)?, float(y)?)),
            ("scale", [a]) => mods.scale = Some(float(a)?),
            ("rotate", [a]) => mods.rotate = Some(float(a)?),
            ("pulse_when", [c, s, t]) => {
                let t_ms = float(t)?;
                if t_ms <= 0.0 {
                    return err(t, "the half period is in milliseconds, above 0");
                }
                mods.pulse = Some((self.bool_expr(c)?, float(s)?, t_ms));
            }
            ("pulse_opacity_when", [c, a, t]) => {
                let t_ms = float(t)?;
                if t_ms <= 0.0 {
                    return err(t, "the half period is in milliseconds, above 0");
                }
                mods.pulse_opacity = Some((self.bool_expr(c)?, float(a)?, t_ms));
            }
            ("scale_when", [c, a]) => mods
                .effects
                .push((self.bool_expr(c)?, Effect::Scale(float(a)?))),
            ("rotate_when", [c, a]) => mods
                .effects
                .push((self.bool_expr(c)?, Effect::Rotate(float(a)?))),
            ("opacity_when", [c, a]) => {
                let v = float(a)?;
                if !(0.0..=1.0).contains(&v) {
                    return err(a, "opacity must be between 0.0 and 1.0");
                }
                mods.effects.push((self.bool_expr(c)?, Effect::Opacity(v)));
            }
            ("offset_when", [c, x, y]) => mods
                .effects
                .push((self.bool_expr(c)?, Effect::Offset(float(x)?, float(y)?))),
            ("animation", [a]) => mods.anim = Some(parse_anim(a)?),
            ("key", [a]) => mods.key = Some(self.str_expr(a)?),
            ("absolute_fill", []) => mods.absolute_fill = true,
            ("on_double_tap", [a]) => mods.double_tap = Some(self.press_handler(a)?),
            ("on_swipe", [d, a]) => {
                let dir = match d {
                    Expr::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
                    _ => None,
                };
                let dir = match dir.as_deref() {
                    Some("Left") => Swipe::Left,
                    Some("Right") => Swipe::Right,
                    Some("Up") => Swipe::Up,
                    Some("Down") => Swipe::Down,
                    _ => {
                        return err(
                            d,
                            "expected `Swipe::Left`, `Swipe::Right`, `Swipe::Up` or `Swipe::Down`",
                        );
                    }
                };
                if mods.swipes.iter().any(|(x, _)| *x == dir) {
                    return err(d, "one handler per swipe direction");
                }
                mods.swipes.push((dir, self.press_handler(a)?));
            }
            ("animate_size", [a]) => {
                if self.in_component() {
                    return err(
                        &mc.method,
                        "`.animate_size(..)` is for screens (it animates view-model changes)",
                    );
                }
                mods.animate_size = Some(parse_anim(a)?)
            }
            _ => return bad(),
        }
        Ok(())
    }

    fn block_node(&self, b: &syn::Block) -> syn::Result<Node> {
        match b.stmts.as_slice() {
            [Stmt::Expr(e, None)] => self.node(e),
            _ => err(b, "a view branch must contain exactly one view expression"),
        }
    }

    fn container(&self, m: &ExprMacro) -> syn::Result<Node> {
        let name = m
            .mac
            .path
            .segments
            .last()
            .map(|s| s.ident.to_string())
            .unwrap_or_default();
        let items = m.mac.parse_body_with(
            syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated,
        )?;
        let children = items
            .iter()
            .map(|e| self.node(e))
            .collect::<syn::Result<Vec<_>>>()?;
        let flex = |direction| Node::Flex {
            direction,
            gap: 0.0,
            justify: Justify::Start,
            align: None,
            wrap: false,
            children: children.clone(),
            mods: Mods::default(),
        };
        match name.as_str() {
            "vstack" => Ok(flex(Direction::Column)),
            "hstack" => Ok(flex(Direction::Row)),
            "zstack" => Ok(Node::Overlay {
                children,
                mods: Mods::default(),
            }),
            _ => err(m, format!("unknown container macro `{name}!`")),
        }
    }

    fn str_expr(&self, e: &Expr) -> syn::Result<StrExpr> {
        match e {
            Expr::Lit(l) => match &l.lit {
                Lit::Str(s) => Ok(StrExpr::Literal(s.value())),
                _ => err(l, "expected a string"),
            },
            Expr::Reference(r) => self.str_expr(&r.expr),
            Expr::Field(_) => Ok(StrExpr::VmField(self.vm_path(e)?)),
            // A `&str` design token: `icons::MORE` / `MORE`.
            Expr::Path(p)
                if p.path.segments.len() > 1
                    || p.path.get_ident().is_some_and(|i| {
                        let n = i.to_string();
                        self.param(&n).is_none() && n.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                    }) =>
            {
                match theme::token(e, "text")? {
                    Some(theme::Token::Str(v)) => Ok(StrExpr::Literal(v)),
                    Some(_) => err(e, "this constant is not a `&str`"),
                    // Macro mode: the CLI resolves it.
                    None => Ok(StrExpr::Literal(String::new())),
                }
            }
            Expr::Path(p) if p.path.get_ident().is_some() => {
                let n = p.path.get_ident().unwrap().to_string();
                match self.param(&n) {
                    Some(ParamKind::Str) => Ok(StrExpr::Param(n)),
                    _ => err(
                        p,
                        format!("`{n}` is not a `Str` parameter of this component"),
                    ),
                }
            }
            Expr::Macro(m) if m.mac.path.is_ident("tr") => {
                let key: syn::LitStr = m.mac.parse_body()?;
                Ok(StrExpr::Tr {
                    key: key.value(),
                    span: key.span(),
                })
            }
            other => err(
                other,
                format!("text must be a literal, a view-model field or `tr!(..)`; this is {HINT}"),
            ),
        }
    }

    fn bool_expr(&self, e: &Expr) -> syn::Result<BoolExpr> {
        match e {
            Expr::Lit(l) => match &l.lit {
                Lit::Bool(b) => Ok(BoolExpr::Literal(b.value)),
                _ => err(l, "expected a bool"),
            },
            Expr::Field(_) => Ok(BoolExpr::VmField(self.vm_path(e)?)),
            Expr::Path(p) if p.path.get_ident().is_some() => {
                let n = p.path.get_ident().unwrap().to_string();
                match self.param(&n) {
                    Some(ParamKind::Bool) => Ok(BoolExpr::Param(n)),
                    _ => err(p, format!("condition is {HINT}")),
                }
            }
            Expr::MethodCall(mc)
                if mc.method == "busy"
                    && mc.args.is_empty()
                    && is_ident(&mc.receiver, "ui")
                    && !self.in_component() =>
            {
                Ok(BoolExpr::Busy)
            }
            Expr::MethodCall(mc)
                if mc.method == "color_scheme_is"
                    && mc.args.len() == 1
                    && is_ident(&mc.receiver, "ui")
                    && !self.in_component() =>
            {
                Ok(BoolExpr::SchemeIs(color_scheme(&mc.args[0])?))
            }
            Expr::MethodCall(mc)
                if mc.method == "dark_mode"
                    && mc.args.is_empty()
                    && is_ident(&mc.receiver, "ui")
                    && !self.in_component() =>
            {
                Ok(BoolExpr::Dark)
            }
            Expr::MethodCall(mc) if mc.method == "get" && mc.args.is_empty() => {
                match ident_of(&mc.receiver) {
                    Some(n) if self.is_state(&n) => Ok(BoolExpr::State(n)),
                    _ => err(
                        mc,
                        "`.get()` is only allowed on visual state declared with `ui.state(..)`",
                    ),
                }
            }
            Expr::Unary(u) if matches!(u.op, UnOp::Not(_)) => {
                Ok(BoolExpr::Not(Box::new(self.bool_expr(&u.expr)?)))
            }
            Expr::Binary(b) => {
                let (l, r) = (self.bool_expr(&b.left)?, self.bool_expr(&b.right)?);
                match b.op {
                    BinOp::And(_) => Ok(BoolExpr::And(Box::new(l), Box::new(r))),
                    BinOp::Or(_) => Ok(BoolExpr::Or(Box::new(l), Box::new(r))),
                    _ => err(b, format!("operator is {HINT}")),
                }
            }
            Expr::Paren(p) => self.bool_expr(&p.expr),
            other => err(other, format!("condition is {HINT}")),
        }
    }

    fn handler(&self, e: &Expr) -> syn::Result<Handler> {
        if let Expr::Path(p) = e
            && let Some(id) = p.path.get_ident()
            && self.param(&id.to_string()) == Some(ParamKind::Handler)
        {
            return Ok(Handler::Param(id.to_string()));
        }
        let Expr::MethodCall(mc) = e else {
            return err(
                e,
                "a handler must be `ui.send(Event::X)` or `state.toggle()` — closures with logic are not allowed in UI",
            );
        };
        match mc.method.to_string().as_str() {
            "send" if is_ident(&mc.receiver, "ui") && mc.args.len() == 1 => {
                let (p, call_args) = match &mc.args[0] {
                    Expr::Path(p) => (p, vec![]),
                    Expr::Call(c) => match &*c.func {
                        Expr::Path(p) => {
                            let mut v = vec![];
                            for a in &c.args {
                                match self.arg(a)? {
                                    Arg::Handler(_) => {
                                        return err(a, "an event cannot carry a handler");
                                    }
                                    x => v.push(x),
                                }
                            }
                            if v.len() != 1 {
                                return err(
                                    c,
                                    "an event variant carries one value: `Ev::Open(&row.id)`",
                                );
                            }
                            (p, v)
                        }
                        other => return err(other, "expected `EventType::Variant(value)`"),
                    },
                    other => {
                        return err(
                            other,
                            "expected an event variant like `CounterEvent::Increment`",
                        );
                    }
                };
                let segs: Vec<String> = p
                    .path
                    .segments
                    .iter()
                    .map(|s| s.ident.to_string())
                    .collect();
                match segs.as_slice() {
                    [en, v] => Ok(Handler::Send {
                        enum_name: en.clone(),
                        variant: v.clone(),
                        args: call_args,
                    }),
                    _ => err(p, "expected `EventType::Variant`"),
                }
            }
            "send_with" if is_ident(&mc.receiver, "ui") && mc.args.len() == 1 => {
                let Expr::Path(p) = &mc.args[0] else {
                    return err(
                        &mc.args[0],
                        "expected an event variant like `Event::Scrolled`",
                    );
                };
                let segs: Vec<String> = p
                    .path
                    .segments
                    .iter()
                    .map(|s| s.ident.to_string())
                    .collect();
                match segs.as_slice() {
                    [en, v] => Ok(Handler::SendWith {
                        enum_name: en.clone(),
                        variant: v.clone(),
                        span: p.span(),
                    }),
                    _ => err(p, "expected `EventType::Variant`"),
                }
            }
            m @ ("scroll_to" | "scroll_to_end" | "flash_indicators" | "scroll_to_index" | "scroll_to_index_at"
            | "scroll_to_id" | "scroll_to_id_at" | "scroll_to_section") => {
                let target = match ident_of(&mc.receiver) {
                    Some(n) if self.scroll_refs.contains(&n) => n,
                    _ => {
                        return err(
                            &mc.receiver,
                            format!("`.{m}()` is called on a `let x = ui.scroll_ref();` handle"),
                        );
                    }
                };
                let args: Vec<&Expr> = mc.args.iter().collect();
                let action = match (m, args.as_slice()) {
                    ("scroll_to", [x, y, a]) => ScrollAction::To {
                        x: float(x)?,
                        y: float(y)?,
                        animated: bool_lit(a)?,
                    },
                    ("scroll_to_end", [a]) => ScrollAction::ToEnd {
                        animated: bool_lit(a)?,
                    },
                    ("flash_indicators", []) => ScrollAction::FlashIndicators,
                    ("scroll_to_index", [i, a]) => ScrollAction::ToIndex {
                        index: self.scroll_value(i, true)?,
                        position: 0.0,
                        animated: bool_lit(a)?,
                    },
                    ("scroll_to_index_at", [i, p, a]) => ScrollAction::ToIndex {
                        index: self.scroll_value(i, true)?,
                        position: view_position(p)?,
                        animated: bool_lit(a)?,
                    },
                    ("scroll_to_id", [i, a]) => ScrollAction::ToId {
                        id: self.scroll_value(i, false)?,
                        position: 0.0,
                        animated: bool_lit(a)?,
                    },
                    ("scroll_to_id_at", [i, p, a]) => ScrollAction::ToId {
                        id: self.scroll_value(i, false)?,
                        position: view_position(p)?,
                        animated: bool_lit(a)?,
                    },
                    ("scroll_to_section", [i, a]) => ScrollAction::ToSection {
                        index: self.scroll_value(i, true)?,
                        animated: bool_lit(a)?,
                    },
                    _ => {
                        return err(
                            mc,
                            "expected `scroll_to(x, y, animated)`, `scroll_to_end(animated)`, `flash_indicators()`, `scroll_to_index(i, animated)`, `scroll_to_index_at(i, view_position, animated)`, `scroll_to_id(id, animated)`, `scroll_to_id_at(id, view_position, animated)` or `scroll_to_section(i, animated)`",
                        );
                    }
                };
                Ok(Handler::Scroll { target, action })
            }
            "toggle" if mc.args.is_empty() => match ident_of(&mc.receiver) {
                Some(n) if self.is_state(&n) => Ok(Handler::Toggle(n)),
                _ => err(mc, "`.toggle()` is only allowed on visual state"),
            },
            m @ ("push" | "present" | "push_with" | "present_with")
                if is_ident(&mc.receiver, "ui") =>
            {
                let with = m.ends_with("_with");
                let args: Vec<&Expr> = mc.args.iter().collect();
                let (screen, rest) = match (with, args.as_slice()) {
                    (false, [s]) => (*s, None),
                    (true, [s, a]) => (*s, Some(*a)),
                    _ => {
                        return err(
                            mc,
                            format!(
                                "expected `ui.{0}(screen)` or `ui.{0}_with(screen, args)`; args are one value or a tuple",
                                m.trim_end_matches("_with")
                            ),
                        );
                    }
                };
                let Some(name) = ident_of(screen) else {
                    return err(screen, "expected a screen function name, e.g. `set_detail`");
                };
                let mut route_args = vec![];
                if let Some(a) = rest {
                    let items: Vec<&Expr> = match a {
                        Expr::Tuple(t) => t.elems.iter().collect(),
                        other => vec![other],
                    };
                    for e in items {
                        match self.arg(e)? {
                            Arg::Handler(_) => {
                                return err(e, "a screen parameter cannot be a handler");
                            }
                            a => route_args.push(a),
                        }
                    }
                }
                let route = Route {
                    screen: name,
                    args: route_args,
                    span: screen.span(),
                };
                Ok(if m.starts_with("push") {
                    Handler::Push(route)
                } else {
                    Handler::Present(route)
                })
            }
            m @ ("confirm" | "confirm_destructive") if is_ident(&mc.receiver, "ui") => {
                let args: Vec<&Expr> = mc.args.iter().collect();
                let [t, msg, action, cancel, h] = args.as_slice() else {
                    return err(
                        mc,
                        format!(
                            "expected `ui.{m}(title, message, action_label, cancel_label, handler)`"
                        ),
                    );
                };
                let then = self.handler(h)?;
                let id = self.confirms.get();
                self.confirms.set(id + 1);
                Ok(Handler::Confirm(Box::new(Confirm {
                    id,
                    title: self.str_expr(t)?,
                    message: self.str_expr(msg)?,
                    action: self.str_expr(action)?,
                    cancel: self.str_expr(cancel)?,
                    destructive: m == "confirm_destructive",
                    then,
                })))
            }
            "open_url" if is_ident(&mc.receiver, "ui") && mc.args.len() == 1 => {
                Ok(Handler::OpenUrl(self.str_expr(&mc.args[0])?))
            }
            "set_color_scheme" if is_ident(&mc.receiver, "ui") && mc.args.len() == 1 => {
                Ok(Handler::SetColorScheme(color_scheme(&mc.args[0])?))
            }
            "select_tab" if is_ident(&mc.receiver, "ui") && mc.args.len() == 1 => {
                match last_segment(&mc.args[0]) {
                    Some(screen) => Ok(Handler::SelectTab(screen)),
                    None => err(&mc.args[0], "`ui.select_tab(screen)` takes a tab's root screen function"),
                }
            }
            m @ ("pop" | "pop_to_root" | "dismiss")
                if is_ident(&mc.receiver, "ui") && mc.args.is_empty() =>
            {
                Ok(match m {
                    "pop" => Handler::Pop,
                    "pop_to_root" => Handler::PopToRoot,
                    _ => Handler::Dismiss,
                })
            }
            m @ ("then" | "then_if") => {
                let first = self.handler(&mc.receiver)?;
                if !matches!(first, Handler::Send { .. } | Handler::Then { .. }) {
                    return err(
                        &mc.receiver,
                        format!(
                            "`.{m}(..)` follows `ui.send(Event::X)`: it runs after app logic handled the event"
                        ),
                    );
                }
                let args: Vec<&Expr> = mc.args.iter().collect();
                let (cond, next) = match (m, args.as_slice()) {
                    ("then", [n]) => (None, *n),
                    ("then_if", [c, n]) => {
                        let c = self.bool_expr(c)?;
                        (Some(c), *n)
                    }
                    _ => {
                        return err(
                            mc,
                            "expected `.then(handler)` or `.then_if(vm.flag, handler)`",
                        );
                    }
                };
                let next = self.handler(next)?;
                // A longer chain: one more step after the same event.
                if let Handler::Then { first, cond: c0, next: n0, mut more } = first {
                    more.push((cond, next));
                    return Ok(Handler::Then { first, cond: c0, next: n0, more });
                }
                Ok(Handler::Then {
                    first: Box::new(first),
                    cond,
                    next: Box::new(next),
                    more: vec![],
                })
            }
            _ => err(
                mc,
                "a handler must be `ui.send(Event::X)`, `state.toggle()` or navigation (`ui.push(screen)`, `ui.pop()`, ..)",
            ),
        }
    }

    /// A handler that receives no view data (`send_with` is for scroll events).
    fn plain_handler(&self, e: &Expr, what: &str) -> syn::Result<Handler> {
        let h = self.handler(e)?;
        if matches!(h, Handler::SendWith { .. }) {
            return err(e, format!("`{what}` carries no data; use `ui.send(..)`"));
        }
        Ok(h)
    }

    /// A component-call argument, classified by its syntax.
    fn arg(&self, e: &Expr) -> syn::Result<Arg> {
        match e {
            // `&[theme::A, theme::B]`: colors for a native view.
            Expr::Reference(r) if matches!(&*r.expr, Expr::Array(_)) => self.arg(&r.expr),
            Expr::Array(a) => Ok(Arg::Colors(a.elems.iter().map(rgb).collect::<syn::Result<_>>()?)),
            Expr::Call(c) if matches!(path_name(&c.func).as_deref(), Some("rgb" | "rgba")) => Ok(Arg::Color(rgb(e)?)),
            // A view passed to a native view's slot.
            _ if is_view_expr(e) => Ok(Arg::View(Box::new(self.node(e)?))),
            Expr::Reference(r) => self.arg(&r.expr),
            // `row.id.clone()`: the field itself (an owned value for an event payload).
            Expr::MethodCall(mc)
                if mc.method == "clone"
                    && mc.args.is_empty()
                    && matches!(&*mc.receiver, Expr::Field(_)) =>
            {
                self.arg(&mc.receiver)
            }
            Expr::Paren(p) => self.arg(&p.expr),
            Expr::Field(_) => Ok(Arg::Field(self.vm_path(e)?)),
            Expr::Path(p)
                if p.path.get_ident().is_some_and(|i| self.param(&i.to_string()).is_some()) =>
            {
                Ok(Arg::Param(p.path.get_ident().unwrap().to_string()))
            }
            // A design token: `theme::CHEVRON` (text) or `theme::SPACE_M` (number).
            Expr::Path(p)
                if p.path.segments.len() > 1
                    || p.path.get_ident().is_some_and(|i| {
                        i.to_string().chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                    }) =>
            {
                match theme::token(e, "text or number")? {
                    Some(theme::Token::Str(v)) => Ok(Arg::Str(StrExpr::Literal(v))),
                    Some(theme::Token::Num(v)) => Ok(Arg::Num(v)),
                    Some(theme::Token::Color(..)) => Ok(Arg::Color(rgb(e)?)),
                    Some(_) => err(e, "a component takes text, numbers, flags and colors; pass fonts inside it"),
                    // Macro mode: rustc checks the type; the CLI resolves the value.
                    None => Ok(Arg::Str(StrExpr::Literal(String::new()))),
                }
            }
            Expr::Path(p) if p.path.get_ident().is_some() => {
                let n = p.path.get_ident().unwrap().to_string();
                err(p, format!("`{n}` is {HINT}"))
            }
            Expr::Lit(l) => match &l.lit {
                Lit::Str(s) => Ok(Arg::Str(StrExpr::Literal(s.value()))),
                Lit::Bool(b) => Ok(Arg::Bool(BoolExpr::Literal(b.value))),
                Lit::Int(_) | Lit::Float(_) => Ok(Arg::Num(float(e)?)),
                _ => err(l, "unsupported literal"),
            },
            Expr::Macro(m) if m.mac.path.is_ident("tr") => Ok(Arg::Str(self.str_expr(e)?)),
            Expr::MethodCall(mc)
                if [
                    "send",
                    "send_with",
                    "toggle",
                    "push",
                    "push_with",
                    "present",
                    "present_with",
                    "pop",
                    "pop_to_root",
                    "dismiss",
                    "select_tab",
                    "then",
                    "then_if",
                    "confirm",
                    "confirm_destructive",
                    "open_url",
                    "set_color_scheme",
                    "scroll_to",
                    "scroll_to_end",
                    "flash_indicators",
                    "scroll_to_index",
                    "scroll_to_index_at",
                    "scroll_to_id",
                    "scroll_to_id_at",
                    "scroll_to_section",
                ]
                .iter()
                .any(|m| mc.method == m) =>
            {
                // `ui.send_with(..)` only fits a native view's value handler (`realnative check`).
                Ok(Arg::Handler(self.handler(e)?))
            }
            _ => Ok(Arg::Bool(self.bool_expr(e)?)),
        }
    }

    /// `vm.a.b` → `["a", "b"]`; a row field `row.a` → `["@row", "a"]`.
    /// `vm.x` / `row.x` / an `f64` parameter of the enclosing component.
    fn num_ref(&self, e: &Expr) -> syn::Result<NumRef> {
        if let Expr::Path(p) = e
            && let Some(i) = p.path.get_ident()
            && self.param(&i.to_string()) == Some(ParamKind::Num)
        {
            return Ok(NumRef::Param(i.to_string()));
        }
        self.vm_path(e).map(NumRef::Field)
    }

    /// A row index (`index`) or id for a scroll method: a literal, or a view-model / row field.
    fn scroll_value(&self, e: &Expr, index: bool) -> syn::Result<ScrollValue> {
        match e {
            Expr::Reference(r) => self.scroll_value(&r.expr, index),
            Expr::Paren(p) => self.scroll_value(&p.expr, index),
            Expr::MethodCall(mc) if mc.method == "clone" && mc.args.is_empty() => self.scroll_value(&mc.receiver, index),
            Expr::Lit(syn::ExprLit { lit: Lit::Int(i), .. }) => Ok(ScrollValue::Int(i.base10_parse()?)),
            Expr::Lit(syn::ExprLit { lit: Lit::Str(v), .. }) if !index => Ok(ScrollValue::Str(v.value())),
            Expr::Field(_) => Ok(ScrollValue::Field(self.vm_path(e)?)),
            _ if index => err(e, "expected a row index: a whole number or a view-model / row field"),
            _ => err(e, "expected a row id: a literal or a view-model / row field"),
        }
    }

    fn vm_path(&self, e: &Expr) -> syn::Result<Vec<String>> {
        let mut out = vec![];
        let mut cur = e;
        loop {
            match cur {
                Expr::Field(f) => {
                    match &f.member {
                        syn::Member::Named(n) => out.push(n.to_string()),
                        syn::Member::Unnamed(_) => return err(f, "tuple fields are not supported"),
                    }
                    cur = &f.base;
                }
                Expr::Reference(r) => cur = &r.expr,
                Expr::Path(p) if p.path.is_ident("vm") => {
                    if self.in_component() {
                        return err(
                            e,
                            "components get data through their parameters, not from `vm`",
                        );
                    }
                    break;
                }
                Expr::Path(p)
                    if p.path
                        .get_ident()
                        .is_some_and(|i| self.rows.borrow().iter().any(|r| i == r.as_str())) =>
                {
                    out.push(format!("@{}", p.path.get_ident().unwrap()));
                    break;
                }
                other => return err(other, "field access must start at `vm` or a list row"),
            }
        }
        out.reverse();
        if out.len() < 2 && out.first().is_some_and(|f| f.starts_with('@')) {
            return err(e, "use a field of the row: `row.name`");
        }
        Ok(out)
    }
}

fn keyboard_dismiss(a: &Expr) -> syn::Result<KeyboardDismiss> {
    enum_arg(
        a,
        "KeyboardDismiss",
        &[
            ("None", KeyboardDismiss::None),
            ("OnDrag", KeyboardDismiss::OnDrag),
            ("Interactive", KeyboardDismiss::Interactive),
        ],
    )
}

fn enum_arg<T: Copy>(e: &Expr, ty: &str, variants: &[(&str, T)]) -> syn::Result<T> {
    if let Expr::Path(p) = e {
        let segs: Vec<String> = p
            .path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect();
        if let [t, v] = segs.as_slice()
            && t == ty
            && let Some((_, val)) = variants.iter().find(|(n, _)| n == v)
        {
            return Ok(*val);
        }
    }
    let names: Vec<String> = variants.iter().map(|(n, _)| format!("{ty}::{n}")).collect();
    err(e, format!("expected one of {}", names.join(", ")))
}

/// `Deceleration::Normal`, `Deceleration::Fast`, `Deceleration::Rate(0.995)`.
fn deceleration(e: &Expr) -> syn::Result<f64> {
    if let Expr::Call(c) = e
        && let Expr::Path(p) = &*c.func
        && quote::quote!(#p).to_string().replace(' ', "") == "Deceleration::Rate"
        && c.args.len() == 1
    {
        let r = float(&c.args[0])?;
        if !(r > 0.0 && r < 1.0) {
            return err(
                &c.args[0],
                "a deceleration rate is between 0 and 1 (normal 0.998, fast 0.99)",
            );
        }
        return Ok(r);
    }
    enum_arg(
        e,
        "Deceleration",
        &[("Normal", DECELERATION_NORMAL), ("Fast", DECELERATION_FAST)],
    )
}

/// `HitShape::Circle`, `HitShape::RoundedRect(12.0)`.
fn hit_shape(e: &Expr) -> syn::Result<HitShape> {
    if let Expr::Call(c) = e
        && let Expr::Path(p) = &*c.func
        && quote::quote!(#p).to_string().replace(' ', "") == "HitShape::RoundedRect"
        && c.args.len() == 1
    {
        return Ok(HitShape::RoundedRect(float(&c.args[0])?));
    }
    enum_arg(
        e,
        "HitShape",
        &[
            ("Rect", HitShape::Rect),
            ("Circle", HitShape::Circle),
            ("Capsule", HitShape::Capsule),
        ],
    )
    .map_err(|_| {
        syn::Error::new_spanned(
            e,
            "expected HitShape::Rect, HitShape::Circle, HitShape::Capsule or HitShape::RoundedRect(radius)",
        )
    })
}

/// `rgb(0x2563EB)` → 0x2563EB.
fn rgb(e: &Expr) -> syn::Result<u32> {
    if let Expr::Path(_) = e {
        return Ok(theme::color_token(e)?.unwrap_or(0));
    }
    if let Expr::Call(c) = e
        && path_name(&c.func).as_deref() == Some("rgb")
        && let [
            Expr::Lit(syn::ExprLit {
                lit: Lit::Int(i), ..
            }),
        ] = c.args.iter().collect::<Vec<_>>().as_slice()
    {
        let v: u32 = i.base10_parse()?;
        if v <= 0xFF_FF_FF {
            return Ok(v);
        }
    }
    err(
        e,
        "expected a color: `rgb(0xRRGGBB)` or a theme token (`theme::PRIMARY`)",
    )
}

fn literal(e: &Expr) -> syn::Result<Literal> {
    match e {
        Expr::Lit(l) => match &l.lit {
            Lit::Bool(b) => Ok(Literal::Bool(b.value)),
            Lit::Int(i) => Ok(Literal::Int(i.base10_parse()?)),
            Lit::Float(f) => Ok(Literal::Float(f.base10_parse()?)),
            Lit::Str(s) => Ok(Literal::Str(s.value())),
            _ => err(l, "unsupported literal"),
        },
        other => err(other, "initial state must be a literal"),
    }
}

/// `linear(ms)`, `ease_in(ms)`, `ease_out(ms)`, `ease_in_out(ms)`, `spring(response, damping)` or a
/// theme `Animation` constant.
pub(crate) fn parse_anim(e: &Expr) -> syn::Result<Anim> {
    if let Expr::Path(_) = e {
        return match theme::token(e, "animation")? {
            Some(Token::Anim(a)) => Ok(a),
            Some(_) => err(e, "this theme constant is not an `Animation`"),
            None => Ok(Anim::EaseInOut(250.0)),
        };
    }
    theme::anim_literal(e)
}

fn parse_transition(e: &Expr) -> syn::Result<Transition> {
    if let Expr::Call(c) = e
        && path_name(&c.func).is_none()
        && let Expr::Path(p) = &*c.func
        && p.path.segments.last().is_some_and(|s| s.ident == "Slide")
        && c.args.len() == 1
    {
        return enum_arg(
            &c.args[0],
            "Edge",
            &[
                ("Top", Transition::SlideTop),
                ("Bottom", Transition::SlideBottom),
                ("Leading", Transition::SlideLeading),
                ("Trailing", Transition::SlideTrailing),
            ],
        );
    }
    enum_arg(
        e,
        "Transition",
        &[("Fade", Transition::Fade), ("Scale", Transition::Scale)],
    )
    .map_err(|_| {
        syn::Error::new_spanned(
            e,
            "expected `Transition::Fade`, `Transition::Scale` or `Transition::Slide(Edge::Bottom)`",
        )
    })
}

fn non_negative(e: &Expr) -> syn::Result<f64> {
    let v = float(e)?;
    if v < 0.0 {
        return err(e, "must not be negative");
    }
    Ok(v)
}

/// A view expression (for a native view's `View` slot): a stack macro, a call of a view function or
/// a component, or modifiers on one of these. Handlers (`ui.send(..)`) and colors are not views.
fn is_view_expr(e: &Expr) -> bool {
    match e {
        Expr::Macro(m) => ["vstack", "hstack", "zstack"].iter().any(|n| m.mac.path.is_ident(n)),
        Expr::Call(c) => !matches!(path_name(&c.func).as_deref(), Some("rgb" | "rgba" | "Some")),
        Expr::MethodCall(mc) => is_view_expr(&mc.receiver),
        Expr::Paren(p) => is_view_expr(&p.expr),
        _ => false,
    }
}

fn float(e: &Expr) -> syn::Result<f64> {
    if let Expr::Path(_) = e {
        return match theme::token(e, "number")? {
            Some(Token::Num(v)) => Ok(v),
            Some(_) => err(e, "this theme constant is not a number (`f64`)"),
            // Macro mode: any positive placeholder passes the range checks; the CLI resolves it.
            None => Ok(1.0),
        };
    }
    if let Expr::Unary(u) = e
        && matches!(u.op, UnOp::Neg(_))
    {
        return float(&u.expr).map(|v| -v);
    }
    if !matches!(e, Expr::Lit(_)) {
        return err(
            e,
            "expected a number: a literal or a theme constant (`theme::SPACE_M`); expressions are not evaluated, so add a constant for the result",
        );
    }
    match literal(e)? {
        Literal::Float(f) => Ok(f),
        Literal::Int(i) => Ok(i as f64),
        _ => err(e, "expected a number"),
    }
}

fn path_name(e: &Expr) -> Option<String> {
    match e {
        Expr::Path(p) => p.path.get_ident().map(|i| i.to_string()),
        _ => None,
    }
}

fn last_segment(e: &Expr) -> Option<String> {
    match e {
        Expr::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
        _ => None,
    }
}

fn ident_of(e: &Expr) -> Option<String> {
    path_name(e)
}

/// Where a row is placed by a scroll method: 0 start, 0.5 middle, 1 end.
fn view_position(e: &Expr) -> syn::Result<f64> {
    let v = float(e)?;
    if !(0.0..=1.0).contains(&v) {
        return err(e, "view_position goes from 0 (start) to 1 (end)");
    }
    Ok(v)
}

fn bool_lit(e: &Expr) -> syn::Result<bool> {
    match e {
        Expr::Lit(syn::ExprLit {
            lit: Lit::Bool(b), ..
        }) => Ok(b.value),
        _ => err(e, "expected `true` or `false`"),
    }
}

fn is_ident(e: &Expr, name: &str) -> bool {
    ident_of(e).as_deref() == Some(name)
}

/// Types exported from app-logic that the generator needs to know about.
#[derive(Debug, Default)]
pub struct LogicTypes {
    /// enum name -> has any variant with fields (UniFFI Kotlin: sealed class vs enum class)
    pub enums: std::collections::BTreeMap<String, bool>,
    pub records: std::collections::BTreeSet<String>,
    /// `#[derive(uniffi::Object)]` types — screen logic objects.
    pub objects: std::collections::BTreeSet<String>,
    /// Logic objects whose `handle` is an `async fn`.
    pub async_handle: std::collections::BTreeSet<String>,
    /// enum -> variant -> payload: `None` for a unit variant, the type name of a single unnamed
    /// field (`Variant(Record)`), or `"?"` for any other shape.
    pub variants:
        std::collections::BTreeMap<String, std::collections::BTreeMap<String, Option<String>>>,
    /// record -> fields (name, type) in declaration order.
    pub record_fields: std::collections::BTreeMap<String, Vec<(String, String)>>,
    /// logic object -> parameters (name, type) of its `#[uniffi::constructor] fn new(..)`: the
    /// screen's route parameters.
    pub constructors: std::collections::BTreeMap<String, Vec<(String, String)>>,
    /// screen name -> its route parameters (filled by the CLI once the screens are known).
    pub screen_params: std::collections::BTreeMap<String, Vec<(String, String)>>,
    /// `#[uniffi::export]` free functions: name -> (parameter count, return type).
    pub functions: std::collections::BTreeMap<String, (usize, String)>,
}

/// Types a route parameter (logic constructor parameter) may have.
pub const ROUTE_PARAM_TYPES: [&str; 8] =
    ["String", "bool", "i32", "i64", "u32", "u64", "f32", "f64"];

pub fn scan_logic(file: &syn::File, out: &mut LogicTypes) {
    for item in &file.items {
        match item {
            syn::Item::Enum(en) if has_derive(&en.attrs, "Enum") => {
                let payload = en
                    .variants
                    .iter()
                    .any(|v| !matches!(v.fields, syn::Fields::Unit));
                out.enums.insert(en.ident.to_string(), payload);
                let vs = en
                    .variants
                    .iter()
                    .map(|v| {
                        let p = match &v.fields {
                            syn::Fields::Unit => None,
                            syn::Fields::Unnamed(u) if u.unnamed.len() == 1 => {
                                let ty = &u.unnamed[0].ty;
                                Some(quote::quote!(#ty).to_string().replace(' ', ""))
                            }
                            _ => Some("?".to_string()),
                        };
                        (v.ident.to_string(), p)
                    })
                    .collect();
                out.variants.insert(en.ident.to_string(), vs);
            }
            syn::Item::Struct(s) if has_derive(&s.attrs, "Record") => {
                out.records.insert(s.ident.to_string());
                let fields = s
                    .fields
                    .iter()
                    .filter_map(|f| {
                        let ty = &f.ty;
                        Some((
                            f.ident.as_ref()?.to_string(),
                            quote::quote!(#ty).to_string().replace(' ', ""),
                        ))
                    })
                    .collect();
                out.record_fields.insert(s.ident.to_string(), fields);
            }
            syn::Item::Struct(s) if has_derive(&s.attrs, "Object") => {
                out.objects.insert(s.ident.to_string());
            }
            syn::Item::Fn(f)
                if f.attrs.iter().any(|a| {
                    a.path().segments.last().is_some_and(|s| s.ident == "export")
                }) =>
            {
                let ret = match &f.sig.output {
                    syn::ReturnType::Default => "()".to_string(),
                    syn::ReturnType::Type(_, t) => quote::quote!(#t).to_string().replace(' ', ""),
                };
                out.functions.insert(f.sig.ident.to_string(), (f.sig.inputs.len(), ret));
            }
            syn::Item::Impl(imp) if imp.trait_.is_none() => {
                let syn::Type::Path(tp) = &*imp.self_ty else {
                    continue;
                };
                let Some(name) = tp.path.get_ident() else {
                    continue;
                };
                let async_handle = imp.items.iter().any(|i| {
                    matches!(i, syn::ImplItem::Fn(f) if f.sig.ident == "handle" && f.sig.asyncness.is_some())
                });
                if async_handle {
                    out.async_handle.insert(name.to_string());
                }
                for i in &imp.items {
                    let syn::ImplItem::Fn(f) = i else { continue };
                    let is_ctor = f.attrs.iter().any(|a| {
                        a.path()
                            .segments
                            .last()
                            .is_some_and(|s| s.ident == "constructor")
                    });
                    if !is_ctor || f.sig.ident != "new" {
                        continue;
                    }
                    let params = f
                        .sig
                        .inputs
                        .iter()
                        .filter_map(|a| match a {
                            FnArg::Typed(pt) => {
                                let Pat::Ident(id) = &*pt.pat else {
                                    return None;
                                };
                                let ty = &pt.ty;
                                Some((
                                    id.ident.to_string(),
                                    quote::quote!(#ty).to_string().replace(' ', ""),
                                ))
                            }
                            FnArg::Receiver(_) => None,
                        })
                        .collect();
                    out.constructors.insert(name.to_string(), params);
                }
            }
            _ => {}
        }
    }
}

fn has_derive(attrs: &[syn::Attribute], what: &str) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("derive")
            && quote::quote!(#a)
                .to_string()
                .replace(' ', "")
                .contains(&format!("uniffi::{what}"))
    })
}

/// `TextRecognizer` → `text_recognizer`.
pub fn snake_case(s: &str) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if ch.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// A `#[rn::platform]` trait found in a native module crate.
#[derive(Debug, Clone)]
pub struct Contract {
    pub name: String,
    pub is_async: bool,
    /// `#[rn::platform(scope = "ui")]`: the adapter is created by the generated root view.
    pub ui_scoped: bool,
}

/// A UI-scoped contract method is called from Rust while the user interacts with the UI, so it
/// must be `async` (the adapter hops to the main thread and awaits the user).
pub fn ui_contract_problems(t: &syn::ItemTrait) -> Vec<syn::Error> {
    t.items
        .iter()
        .filter_map(|i| match i {
            syn::TraitItem::Fn(f) if f.sig.asyncness.is_none() => Some(syn::Error::new_spanned(
                &f.sig,
                "methods of a UI-scoped contract must be `async` (the adapter waits for the user on the main thread)",
            )),
            _ => None,
        })
        .collect()
}

/// Arguments of `#[rn::platform(..)]`: nothing (app scope) or `scope = "app" | "ui"`.
/// Returns whether the contract is UI-scoped.
pub fn platform_scope_from_attr(attr: proc_macro2::TokenStream) -> syn::Result<bool> {
    if attr.is_empty() {
        return Ok(false);
    }
    let nv: syn::MetaNameValue = syn::parse2(attr)?;
    let value = match &nv.value {
        Expr::Lit(syn::ExprLit {
            lit: Lit::Str(s), ..
        }) if nv.path.is_ident("scope") => s.value(),
        _ => {
            return err(
                &nv,
                "expected `#[rn::platform]` or `#[rn::platform(scope = \"ui\")]`",
            );
        }
    };
    match value.as_str() {
        "app" => Ok(false),
        "ui" => Ok(true),
        _ => err(&nv.value, "scope must be \"app\" or \"ui\""),
    }
}

/// Scans a native module crate for `#[rn::platform]` traits and returns problems that UniFFI
/// would only report late (e.g. error fields named `message`, which clash with Kotlin `Throwable.message`).
pub fn scan_module(
    file: &syn::File,
    contracts: &mut Vec<Contract>,
    problems: &mut Vec<syn::Error>,
) {
    for item in &file.items {
        match item {
            syn::Item::Trait(t)
                if t.attrs.iter().any(|a| {
                    a.path()
                        .segments
                        .last()
                        .is_some_and(|s| s.ident == "platform")
                }) =>
            {
                let attr = t
                    .attrs
                    .iter()
                    .find(|a| {
                        a.path()
                            .segments
                            .last()
                            .is_some_and(|s| s.ident == "platform")
                    })
                    .unwrap();
                let args = match &attr.meta {
                    syn::Meta::List(l) => l.tokens.clone(),
                    _ => proc_macro2::TokenStream::new(),
                };
                let ui_scoped = match platform_scope_from_attr(args) {
                    Ok(s) => s,
                    Err(e) => {
                        problems.push(e);
                        false
                    }
                };
                let is_async = t
                    .items
                    .iter()
                    .any(|i| matches!(i, syn::TraitItem::Fn(f) if f.sig.asyncness.is_some()));
                if ui_scoped {
                    problems.extend(ui_contract_problems(t));
                }
                contracts.push(Contract {
                    name: t.ident.to_string(),
                    is_async,
                    ui_scoped,
                });
            }
            syn::Item::Enum(en) if has_derive(&en.attrs, "Error") => {
                for v in &en.variants {
                    for f in &v.fields {
                        if f.ident.as_ref().is_some_and(|i| i == "message") {
                            problems.push(syn::Error::new_spanned(f, "error fields must not be named `message` (clashes with Kotlin `Throwable.message`); use e.g. `detail`"));
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
