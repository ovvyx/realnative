//! RealNative UI authoring API.
//!
//! UI is written as ordinary Rust against these types so that rustc, rust-analyzer and rustfmt
//! work as usual. The functions are **never executed**: `realnative generate` reads the source
//! with `syn` and emits SwiftUI and Jetpack Compose. `#[rn::screen]` validates the restricted
//! UI subset during `cargo check`, so unsupported code is a compile error with a precise span.
#![allow(unused_variables)]

use std::marker::PhantomData;

/// The single view type. Every component returns `View`, so `if`/`else` branches type-check
/// without boxing.
pub struct View(());

/// A displayable string: a literal, a view-model field or `tr!(..)`.
#[derive(Clone, Copy)]
pub struct Str(());

/// An event handler value: `ui.send(Event::X)` or `state.toggle()`. Never a closure with logic.
#[derive(Clone, Copy)]
pub struct Handler(());

impl From<&str> for Str {
    fn from(_: &str) -> Self {
        Str(())
    }
}
impl From<&String> for Str {
    fn from(_: &String) -> Self {
        Str(())
    }
}
impl From<String> for Str {
    fn from(_: String) -> Self {
        Str(())
    }
}

/// Connects a screen to its app-logic events.
pub struct Ui<E>(PhantomData<E>);

impl<E> Ui<E> {
    /// Sends `event` to app logic (one FFI call); the screen re-renders with the returned view model.
    pub fn send(&self, event: E) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// `true` while an event sent to an `async fn handle` is still running (no FFI call: the
    /// generated screen model counts in-flight events). Use it to disable buttons or show progress.
    pub fn busy(&self) -> bool {
        unreachable!("RealNative UI code is never executed")
    }
    /// Sends `event(payload)` to app logic, where the payload record is filled from the data the view
    /// reports. Used for scroll events: the record's fields are `f64` named `x`, `y`,
    /// `content_width`, `content_height`, `viewport_width`, `viewport_height` (points = dp).
    ///
    /// ```ignore
    /// #[derive(uniffi::Record)] pub struct Pos { pub x: f64 }
    /// #[derive(uniffi::Enum)] pub enum Ev { PageSettled(Pos) }
    /// scroll(..).on_momentum_scroll_end(ui.send_with(Ev::PageSettled))
    /// ```
    pub fn send_with<P>(&self, event: fn(P) -> E) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// A handle for scroll view methods: attach it with
    /// `.scroll_ref(r)` and use `r.scroll_to(..)`, `r.scroll_to_end(..)`, `r.flash_indicators()` as
    /// handlers. Purely visual: never crosses FFI.
    pub fn scroll_ref(&self) -> ScrollRef {
        unreachable!("RealNative UI code is never executed")
    }
    /// `true` while the system shows the dark appearance. For
    /// what tokens cannot express: `if ui.dark_mode() { .. } else { .. }`. No FFI. Colors with
    /// `.dark(..)` and `name.dark.png` images switch by themselves.
    pub fn dark_mode(&self) -> bool {
        unreachable!("RealNative UI code is never executed")
    }
    /// Purely visual state (`@State` / `rememberSaveable`); never crosses FFI.
    pub fn state<T>(&self, initial: T) -> State<T> {
        unreachable!("RealNative UI code is never executed")
    }
    /// The navigation bar title, as a statement before the view: `ui.title(tr!("sets.title"));` or
    /// `ui.title(&vm.name);`.
    pub fn title(&self, title: impl Into<Str>) {
        unreachable!("RealNative UI code is never executed")
    }
    /// The screen covers the tab bar while it is shown (a flow pushed from a tab: a form, a
    /// study session), as a statement before the view: `ui.hide_tab_bar();`.
    pub fn hide_tab_bar(&self) {
        unreachable!("RealNative UI code is never executed")
    }
    /// The swipe-back gestures of iOS are off on this screen (a screen of its own swipes: a card
    /// deck); the back button stays. Android's system back is not affected. A statement before the
    /// view: `ui.disable_back_swipe();`.
    pub fn disable_back_swipe(&self) {
        unreachable!("RealNative UI code is never executed")
    }
    /// `assets/images/<name>.png` (its `.dark.png` in dark mode) under the whole screen, the system
    /// bars' area included, filling it (cover): `ui.background_image("welcome_bg");`.
    pub fn background_image(&self, name: &str) {
        unreachable!("RealNative UI code is never executed")
    }
    /// A control at the trailing end of the navigation bar (a "+" or "Edit" button), as a statement
    /// before the view: `ui.header_right(pressable(text(PLUS)).on_press(..));`. The screen needs a bar
    /// (`ui.title(..)`, or any screen above a stack's first).
    /// The screen's color under the whole screen, the system bars' area included (instead of the
    /// theme's page color): `ui.background_color(theme::SHEET);`.
    pub fn background_color(&self, color: Color) {
        unreachable!("RealNative UI code is never executed")
    }
    pub fn header_right(&self, view: View) {
        unreachable!("RealNative UI code is never executed")
    }
    /// Opens `screen` on the current navigation stack (`NavigationStack` / Navigation 3). For a
    /// screen whose logic constructor takes parameters use [`Ui::push_with`].
    pub fn push<S>(&self, screen: S) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// Opens `screen`, passing `args` to its logic constructor `new(..)`: one value or a tuple, in
    /// parameter order: `ui.push_with(set_detail, &vm.set_id)`. `realnative check` validates the
    /// count and types.
    pub fn push_with<S, A>(&self, screen: S, args: A) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// Opens `screen` in a sheet with its own navigation stack (iOS sheet / Material bottom sheet);
    /// swipe down or [`Ui::dismiss`] closes it.
    pub fn present<S>(&self, screen: S) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// [`Ui::present`] with constructor arguments, as [`Ui::push_with`].
    pub fn present_with<S, A>(&self, screen: S, args: A) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// A system confirmation dialog; `handler` runs if the user
    /// confirms: `ui.confirm(tr!("t"), tr!("m"), tr!("ok"), tr!("cancel"), ui.send(Ev::Go))`.
    pub fn confirm(
        &self,
        title: impl Into<Str>,
        message: impl Into<Str>,
        action: impl Into<Str>,
        cancel: impl Into<Str>,
        handler: Handler,
    ) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// [`Ui::confirm`] with the action shown as destructive (red).
    pub fn confirm_destructive(
        &self,
        title: impl Into<Str>,
        message: impl Into<Str>,
        action: impl Into<Str>,
        cancel: impl Into<Str>,
        handler: Handler,
    ) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// A system alert shown while `when` is true (app logic decides: errors, notices); closing it
    /// runs `on_dismiss`, which should clear the flag. A statement before the view:
    /// `ui.alert(vm.has_error, tr!("error"), &vm.error, tr!("ok"), ui.send(Ev::ErrorSeen));`
    pub fn alert(
        &self,
        when: bool,
        title: impl Into<Str>,
        message: impl Into<Str>,
        ok: impl Into<Str>,
        on_dismiss: Handler,
    ) {
        unreachable!("RealNative UI code is never executed")
    }
    /// Runs `handler` each time the screen is shown (first time, and when it is visible again after
    /// back navigation or a tab switch). A statement before the view: `ui.on_appear(ui.send(Ev::Load));`
    pub fn on_appear(&self, handler: Handler) {
        unreachable!("RealNative UI code is never executed")
    }
    /// Opens a link with the system: web, `mailto:`, `tel:`, other apps.
    pub fn open_url(&self, url: impl Into<Str>) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// The app's color scheme: system, light or dark, kept across
    /// launches; the whole app, system dialogs and dark image variants follow it.
    pub fn set_color_scheme(&self, scheme: ColorScheme) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// The scheme chosen with `set_color_scheme` (`System` until then); `dark_mode()` is the
    /// resulting appearance.
    pub fn color_scheme_is(&self, scheme: ColorScheme) -> bool {
        unreachable!("RealNative UI code is never executed")
    }
    /// Back one screen (as the system back button / gesture).
    pub fn pop(&self) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// Shows the tab whose root is `screen` (with its stack as it was): `navigate('Tab')`.
    pub fn select_tab<S>(&self, screen: S) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// Back to the first screen of the current stack.
    pub fn pop_to_root(&self) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// Closes the sheet this screen is in.
    pub fn dismiss(&self) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
}

impl Handler {
    /// After `ui.send(Event::X)`: runs `next` once app logic has handled the event (for an
    /// `async fn handle`, when it finished): `ui.send(Ev::Save).then(ui.pop())`.
    pub fn then(self, next: Handler) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// As [`Handler::then`], only when `cond` holds in the view model the event returned:
    /// `ui.send(Ev::Save).then_if(vm.saved, ui.dismiss())`.
    pub fn then_if(self, cond: bool, next: Handler) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
}

/// The app's root, returned by the `#[rn::app]` function.
pub struct App(());

impl App {
    /// A deep link: `<scheme>://<pattern>` (schemes and web hosts in `realnative.toml` `[links]`)
    /// opens `screen`; `{name}` segments fill its route parameters of that name. A tab's root screen
    /// selects that tab; another screen opens on top of the first tab's root.
    ///
    /// ```ignore
    /// tabs![..].link("projects/{id}", project_detail).link("settings", settings)
    /// ```
    pub fn link<S>(self, pattern: &'static str, screen: S) -> App {
        self
    }

    /// Shows a stack starting at `screen` instead of the app while `open()` is `false`: sign-in,
    /// onboarding (react-navigation "authentication flow"). `open` is an exported app-logic function;
    /// the UI reads it at start, after every event and after `realnative_logic::notify_ui()`.
    ///
    /// ```ignore
    /// tabs![..].gate(app_logic::signed_in, sign_in)
    /// ```
    pub fn gate<S>(self, open: fn() -> bool, screen: S) -> App {
        self
    }

    /// `false`: the tab bar shows icons only; titles stay
    /// the accessibility labels. Needs `.icon(..)` on every tab.
    pub fn show_labels(self, show: bool) -> App {
        self
    }
}
/// One tab of [`tabs!`].
pub struct Tab(());

impl Tab {
    /// Tab bar icon: an asset image (`assets/images/<name>.png`), drawn in the tab bar's colors.
    pub fn icon(self, asset: &'static str) -> Tab {
        self
    }
}

/// One navigation stack starting at `screen`: `#[rn::app] pub fn app() -> App { stack(home) }`.
/// Without an `#[rn::app]` function the app is `stack(<app.start_screen>)`.
pub fn stack<S>(screen: S) -> App {
    unreachable!("RealNative UI code is never executed")
}
/// A tab of the system tab bar; every tab keeps its own navigation stack.
pub fn tab<S>(screen: S, title: impl Into<Str>) -> Tab {
    unreachable!("RealNative UI code is never executed")
}
#[doc(hidden)]
pub fn __tabs(tabs: &[Tab]) -> App {
    unreachable!("RealNative UI code is never executed")
}

/// A scroll view handle declared with [`Ui::scroll_ref`].
pub struct ScrollRef(());

impl ScrollRef {
    /// Scrolls to an offset in points (= dp), clamped to the content.
    pub fn scroll_to(&self, x: f64, y: f64, animated: bool) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// Scrolls to the bottom (vertical) or the right end (horizontal).
    pub fn scroll_to_end(&self, animated: bool) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// Shows the scroll indicators briefly.
    pub fn flash_indicators(&self) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// `list(..)`: scrolls to the row at `index` (a literal, view-model or row field), its start at
    /// the start of the list.
    pub fn scroll_to_index<I: TryInto<i64>>(&self, index: I, animated: bool) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// `list(..)`: as [`ScrollRef::scroll_to_index`], the row placed at `view_position` of the
    /// visible area: 0 start, 0.5 middle, 1 end.
    pub fn scroll_to_index_at<I: TryInto<i64>>(&self, index: I, view_position: f64, animated: bool) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// `list(..)`: scrolls to the row whose `id` is `id` (a literal, view-model or row field).
    pub fn scroll_to_id<T: ?Sized>(&self, id: &T, animated: bool) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// `list(..)`: as [`ScrollRef::scroll_to_id`], the row placed at `view_position` (0 .. 1).
    pub fn scroll_to_id_at<T: ?Sized>(&self, id: &T, view_position: f64, animated: bool) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// `section_list(..)`: scrolls to the header of the section at `index`.
    pub fn scroll_to_section<I: TryInto<i64>>(&self, index: I, animated: bool) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
}

/// Visual state declared with [`Ui::state`].
pub struct State<T>(PhantomData<T>);

impl<T> State<T> {
    pub fn get(&self) -> T {
        unreachable!("RealNative UI code is never executed")
    }
}
impl State<bool> {
    pub fn toggle(&self) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
}

/// Text in a built-in text style (default [`TextStyle::Body`]). Bundled font, explicit line height:
/// identical metrics on iOS and Android (ADR-0009).
pub fn text(s: impl Into<Str>) -> View {
    unreachable!("RealNative UI code is never executed")
}
/// Built-in button: label in [`TextStyle::Button`], min height 48, accessible as a button.
pub fn button(label: impl Into<Str>) -> View {
    unreachable!("RealNative UI code is never executed")
}
/// Makes any view tappable (`.on_press`, `.enabled`); exposed to VoiceOver/TalkBack as one button.
pub fn pressable(content: View) -> View {
    unreachable!("RealNative UI code is never executed")
}
/// Scroll view, vertical by default; `.horizontal()` for a horizontal one.
/// A vertical scroll view takes all the height it is offered, so give it `.flex(1.0)` when it shares a
/// `vstack!` with other views. A horizontal one takes the offered width and is as tall as its content.
pub fn scroll(content: View) -> View {
    unreachable!("RealNative UI code is never executed")
}
/// Remote image, loaded and cached natively (`URLCache` / Coil).
/// Needs `.width(..)` and `.height(..)`; a gray box shows until it loads.
pub fn image(url: impl Into<Str>) -> View {
    unreachable!("RealNative UI code is never executed")
}
/// Bundled image `assets/images/<name>.png`, drawn at 3x (a 96 × 96 px file is 32 × 32 points / dp).
/// Needs `.width(..)` and `.height(..)`.
pub fn asset_image(name: impl Into<Str>) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// How an image fills its box.
#[derive(Clone, Copy)]
pub enum Resize {
    /// Fills the box, cropping (default).
    Cover,
    /// Fits inside the box, keeping the aspect ratio.
    Contain,
    /// Fills the box, distorting.
    Stretch,
}

/// How a change moves (ADR-0008). The same curve and spring on iOS and Android.
#[derive(Clone, Copy)]
pub struct Animation(());
/// Constant speed over `ms` milliseconds.
pub const fn linear(ms: f64) -> Animation {
    Animation(())
}
/// Slow start (cubic Bézier 0.42, 0, 1, 1).
pub const fn ease_in(ms: f64) -> Animation {
    Animation(())
}
/// Slow end (cubic Bézier 0, 0, 0.58, 1).
pub const fn ease_out(ms: f64) -> Animation {
    Animation(())
}
/// Slow start and end (cubic Bézier 0.42, 0, 0.58, 1).
pub const fn ease_in_out(ms: f64) -> Animation {
    Animation(())
}
/// A spring: `response` seconds (period without damping), `damping` 0 < d <= 1 (1 = no bounce).
pub const fn spring(response: f64, damping: f64) -> Animation {
    Animation(())
}

/// How a `show_if(..)` view enters and leaves.
#[derive(Clone, Copy)]
pub enum Transition {
    Fade,
    Scale,
    Slide(Edge),
}
/// How the lines of a text line up (`.text_align(..)`).
#[derive(Clone, Copy)]
pub enum TextAlign {
    Leading,
    Center,
    Trailing,
}

#[derive(Clone, Copy)]
pub enum Edge {
    Top,
    Bottom,
    Leading,
    Trailing,
}

/// `view` over the whole screen, tab bar included, while `cond` holds (a transparent modal): it
/// draws its own backdrop. The system back gesture / button runs `on_dismiss`, which
/// should clear `cond` in app logic. Put it in a `zstack!` over the screen.
pub fn modal(cond: bool, view: View, on_dismiss: Handler) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// The view while `cond` holds, entering and leaving with a transition:
/// `show_if(vm.expanded, text(&vm.details)).transition(Transition::Fade)`.
pub fn show_if(cond: bool, view: View) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// The system's activity indicator (spinning, indeterminate), 20 pt / dp, in `.tint(..)` (default
/// `PRIMARY`): `if vm.loading { spinner() } else { empty() }`.
pub fn spinner() -> View {
    unreachable!("RealNative UI code is never executed")
}

/// A horizontal bar filled to `value` (0.0 ..= 1.0, clamped) in `.tint(..)` (default `PRIMARY`).
/// The track is the background; `.height(..)` is required.
///
/// ```ignore
/// progress_bar(row.mastered).tint(theme::YES).background(theme::TRACK).height(6.0).corner_radius(3.0).clip()
/// ```
pub fn progress_bar(value: f64) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// Text field. The value comes from the view model; edits go to app logic with
/// `.on_change(ui.send_with(Ev::Changed))`. Drawn the same on both platforms; the keyboard is native.
pub fn input(value: impl Into<Str>) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// The software keyboard layout.
#[derive(Clone, Copy)]
pub enum Keyboard {
    Default,
    Email,
    Number,
    Decimal,
    Phone,
    Url,
}

/// Automatic capitalization of typed text.
#[derive(Clone, Copy)]
pub enum Capitalize {
    None,
    Words,
    Sentences,
    Characters,
}

/// When dragging a scroll view or list hides the keyboard.
#[derive(Clone, Copy)]
pub enum KeyboardDismiss {
    /// Dragging leaves the keyboard up (the default).
    None,
    /// The keyboard goes when a drag begins.
    OnDrag,
    /// iOS: the keyboard follows the finger and goes when dragged off; Android: as `OnDrag`.
    Interactive,
}

/// The label of the keyboard's return key.
#[derive(Clone, Copy)]
pub enum ReturnKey {
    Default,
    Done,
    Go,
    Next,
    Search,
    Send,
}

/// Every item at once, inside the enclosing stack: for short lists that are part of a page (inside
/// a `scroll(..)`, where a lazy `list` cannot be). Rows need an `id` like `list` rows.
pub fn each<T, F: Fn(&T) -> View>(items: &[T], row: F) -> View {
    unreachable!("RealNative UI code is never executed")
}

/// Lazily built list: one row view per item, keyed by the item's `id` field.
/// Rows read their item: `list(&vm.sets, |set| text(&set.name))`. Fills the height it is offered
/// (give it `.flex(1.0)` in a `vstack!`).
pub fn list<T, F: Fn(&T) -> View>(items: &[T], row: F) -> View {
    unreachable!("RealNative UI code is never executed")
}
/// A lazily built list in sections: each section has a header (sticky by default) and its rows.
/// `section_list(&vm.groups, |g| &g.items, |g| text(&g.title), |item| text(&item.name))`: the
/// sections and their rows are records with an `id` (row ids need to be unique within a section).
pub fn section_list<S, T, R: Fn(&S) -> &Vec<T>, H: Fn(&S) -> View, F: Fn(&T) -> View>(
    sections: &[S],
    rows: R,
    header: H,
    row: F,
) -> View {
    unreachable!("RealNative UI code is never executed")
}
pub fn empty() -> View {
    unreachable!("RealNative UI code is never executed")
}

/// An sRGB color, `rgb(0x2563EB)`.
#[derive(Clone, Copy)]
pub struct Color(());
pub const fn rgb(hex: u32) -> Color {
    Color(())
}

/// A see-through theme color: `rgba(0x4E3B2C, 0.15)` (a backdrop, a shadow tint). Theme constants only.
pub const fn rgba(hex: u32, alpha: f64) -> Color {
    Color(())
}

impl Color {
    /// The color in dark mode (theme constants): `rgb(0xFFFFFF).dark(0x111827)`.
    pub const fn dark(self, hex: u32) -> Color {
        self
    }
    /// A see-through color in dark mode: `rgba(0x4E3B2C, 0.15).dark_rgba(0x000000, 0.25)`.
    pub const fn dark_rgba(self, hex: u32, alpha: f64) -> Color {
        self
    }
}

/// A theme font: size and line height in points (= dp), `font(15.0, 22.0)`; Inter, regular by
/// default. `.family("Lora")` uses `assets/fonts/Lora-<Weight>.ttf|otf`.
#[derive(Clone, Copy)]
pub struct Font(());
pub const fn font(size: f64, line_height: f64) -> Font {
    Font(())
}
impl Font {
    pub const fn weight(self, weight: Weight) -> Font {
        self
    }
    /// A family from `assets/fonts` (files `<Family>-<Weight>.ttf|otf`, e.g. `Lora-SemiBold.ttf`).
    pub const fn family(self, family: &'static str) -> Font {
        self
    }
}
/// A swipe direction: the way the finger moves.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Swipe {
    Left,
    Right,
    Up,
    Down,
}

/// The app's color scheme: follow the system, or always light / dark.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ColorScheme {
    System,
    Light,
    Dark,
}

/// Font weights (100–900). The bundled Inter has Regular, Semibold and Bold (others map to the
/// nearest); an app family needs a file for each weight it uses.
#[derive(Clone, Copy)]
pub enum Weight {
    Thin,
    ExtraLight,
    Light,
    Regular,
    Medium,
    Semibold,
    Bold,
    ExtraBold,
    Black,
}

/// Built-in type scale (bundled Inter; size / line height in points = dp). Scales with the
/// platform text size setting by one shared factor.
#[derive(Clone, Copy)]
pub enum TextStyle {
    /// 24 / 30, bold
    Title,
    /// 17 / 24, semibold
    Headline,
    /// 15 / 22, regular (default)
    Body,
    /// 13 / 18, regular
    Caption,
    /// 15 / 20, semibold
    Button,
}

/// Shape of the touch area of a `pressable` / `button`.
#[derive(Clone, Copy)]
pub enum HitShape {
    Rect,
    /// Ellipse inscribed in the (expanded) box: a circle for square views.
    Circle,
    Capsule,
    RoundedRect(f64),
}

/// Where snap points sit relative to a scroll view.
#[derive(Clone, Copy)]
pub enum SnapAlign {
    Start,
    Center,
    End,
}

/// How quickly a scroll view stops after a fling.
#[derive(Clone, Copy)]
pub enum Deceleration {
    /// The platform default (0.998).
    Normal,
    /// 0.99.
    Fast,
    /// A custom rate between 0 and 1.
    Rate(f64),
}

/// Main-axis distribution in `vstack!`/`hstack!`.
#[derive(Clone, Copy)]
pub enum Justify {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

/// Cross-axis alignment of children. Default: `Stretch` in columns, `Start` in rows.
#[derive(Clone, Copy)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
}

#[doc(hidden)]
pub fn __container(children: &[View]) -> View {
    unreachable!("RealNative UI code is never executed")
}

#[doc(hidden)]
pub fn __tr(key: &'static str) -> Str {
    Str(())
}

impl View {
    /// How a `show_if(..)` view enters and leaves (default `Transition::Fade`).
    pub fn transition(self, t: Transition) -> View {
        self
    }
    /// How this view's `*_when` effects (or a `show_if` transition) move: `.animation(spring(0.4, 0.8))`.
    pub fn animation(self, a: Animation) -> View {
        self
    }
    /// Scales the view; the layout keeps its size.
    pub fn scale(self, s: f64) -> View {
        self
    }
    /// Rotates the view by degrees.
    pub fn rotate(self, degrees: f64) -> View {
        self
    }
    /// Scaled while `cond` holds, animated with `.animation(..)`.
    /// While `cond` holds the view grows to `scale` and back, again and again (`half_period_ms` each
    /// way); then it settles at its size. A recording microphone, a live badge.
    pub fn pulse_when(self, cond: bool, scale: f64, half_period_ms: f64) -> View {
        self
    }
    /// While `cond` holds the view fades to `opacity` and back, again and again (`half_period_ms`
    /// each way); then it settles fully opaque. A placeholder while something loads.
    pub fn pulse_opacity_when(self, cond: bool, opacity: f64, half_period_ms: f64) -> View {
        self
    }
    pub fn scale_when(self, cond: bool, s: f64) -> View {
        self
    }
    /// Rotated by degrees while `cond` holds, animated with `.animation(..)`.
    pub fn rotate_when(self, cond: bool, degrees: f64) -> View {
        self
    }
    /// This opacity while `cond` holds, animated with `.animation(..)`.
    pub fn opacity_when(self, cond: bool, opacity: f64) -> View {
        self
    }
    /// Moved while `cond` holds, animated with `.animation(..)`.
    pub fn offset_when(self, cond: bool, x: f64, y: f64) -> View {
        self
    }
    /// Size changes of this view animate (Compose `animateContentSize`, SwiftUI implicit animation).
    pub fn animate_size(self, a: Animation) -> View {
        self
    }
    /// Space outside the box and its background, counted by the layout.
    pub fn margin(self, all: f64) -> View {
        self
    }
    /// Margin on the left and right.
    pub fn margin_h(self, v: f64) -> View {
        self
    }
    /// Margin above and below.
    pub fn margin_v(self, v: f64) -> View {
        self
    }
    /// The smallest width the layout may give.
    pub fn min_width(self, v: f64) -> View {
        self
    }
    /// The largest width the layout may give.
    pub fn max_width(self, v: f64) -> View {
        self
    }
    /// The smallest height the layout may give.
    pub fn min_height(self, v: f64) -> View {
        self
    }
    /// The largest height the layout may give.
    pub fn max_height(self, v: f64) -> View {
        self
    }
    /// width / height: `.width(..)` plus `.aspect_ratio(16.0 / 9.0)`.
    pub fn aspect_ratio(self, ratio: f64) -> View {
        self
    }
    /// A border drawn inside the box, following its corner radius.
    pub fn border(self, width: f64, color: Color) -> View {
        self
    }
    /// Clips the content to the box and its corner radius.
    pub fn clip(self) -> View {
        self
    }
    /// Opacity, 0.0 ..= 1.0.
    pub fn opacity(self, v: f64) -> View {
        self
    }
    /// A shadow under the box shape: color, opacity, blur radius, offset; the same on iOS and Android
    /// (not Android `elevation`).
    pub fn shadow(self, color: Color, opacity: f64, radius: f64, x: f64, y: f64) -> View {
        self
    }
    /// Linear gradient background, top to bottom.
    pub fn gradient(self, from: Color, to: Color) -> View {
        self
    }
    /// Linear gradient background, leading to trailing.
    pub fn gradient_horizontal(self, from: Color, to: Color) -> View {
        self
    }
    /// Moves the view without changing the layout.
    pub fn offset(self, x: f64, y: f64) -> View {
        self
    }
    /// A theme font for a `text(..)`: `.font(theme::LABEL)` (instead of a built-in `.style(..)`).
    pub fn font(self, font: Font) -> View {
        self
    }
    /// Applies a `#[rn::style]` function: `.apply(card)`. Modifiers after it
    /// refine it.
    pub fn apply(self, style: fn(View) -> View) -> View {
        self
    }
    /// How an image fills its box.
    pub fn resize(self, resize: Resize) -> View {
        self
    }
    /// Draws an image in one color, keeping its alpha: icons.
    pub fn tint(self, color: Color) -> View {
        self
    }
    /// Placeholder of an `input(..)`.
    /// The placeholder's color of an `input(..)`.
    pub fn placeholder_color(self, color: Color) -> View {
        self
    }
    /// An `input(..)` without its own box (border, background, padding): its container draws one.
    pub fn plain(self) -> View {
        self
    }
    pub fn placeholder(self, text: impl Into<Str>) -> View {
        self
    }
    /// Every edit: `ui.send_with(Ev::Changed)` where the variant is `Changed(String)`.
    pub fn on_change(self, handler: Handler) -> View {
        self
    }
    /// The return key was pressed.
    pub fn on_submit(self, handler: Handler) -> View {
        self
    }
    /// The field got focus.
    pub fn on_focus(self, handler: Handler) -> View {
        self
    }
    /// The field lost focus.
    pub fn on_blur(self, handler: Handler) -> View {
        self
    }
    /// The software keyboard layout.
    pub fn keyboard(self, keyboard: Keyboard) -> View {
        self
    }
    /// Automatic capitalization (default `Sentences`).
    pub fn capitalize(self, capitalize: Capitalize) -> View {
        self
    }
    /// Autocorrection on or off.
    pub fn autocorrect(self, on: bool) -> View {
        self
    }
    /// The label of the keyboard's return key.
    pub fn return_key(self, key: ReturnKey) -> View {
        self
    }
    /// Hidden input for passwords (single-line).
    pub fn secure(self) -> View {
        self
    }
    /// Several lines; grows with its text.
    pub fn multiline(self) -> View {
        self
    }
    /// At most this many characters.
    pub fn max_length(self, characters: u32) -> View {
        self
    }
    /// Focused when the screen appears.
    pub fn auto_focus(self) -> View {
        self
    }
    /// List header, scrolls with the rows.
    pub fn header(self, view: View) -> View {
        self
    }
    /// List footer.
    pub fn footer(self, view: View) -> View {
        self
    }
    /// Shown instead of the rows when the list is empty; header and
    /// footer stay.
    pub fn empty(self, view: View) -> View {
        self
    }
    /// Between rows, not before the first or after the last.
    pub fn separator(self, view: View) -> View {
        self
    }
    /// Padding inside the scrolling area around header, rows and footer: one value for all sides.
    pub fn content_padding(self, all: f64) -> View {
        self
    }
    /// Padding inside the scrolling area on the left and right (a horizontal list's ends).
    pub fn content_padding_h(self, value: f64) -> View {
        self
    }
    /// Padding inside the scrolling area at the top and bottom.
    pub fn content_padding_v(self, value: f64) -> View {
        self
    }
    /// Called once per content length when the end is closer than the
    /// threshold. Use it to load the next page.
    pub fn on_end_reached(self, handler: Handler) -> View {
        self
    }
    /// Distance from the end in visible lengths (default 0.5).
    pub fn end_reached_threshold(self, visible_lengths: f64) -> View {
        self
    }
    /// Space between children of `vstack!`/`hstack!`, in points (iOS) = dp (Android).
    pub fn gap(self, value: f64) -> View {
        self
    }
    pub fn justify(self, value: Justify) -> View {
        self
    }
    /// This view's alignment in its stack instead of the stack's (`alignSelf`): a full-width button
    /// in a centered column is `.align_self(Align::Stretch)`.
    /// The view's identity: when it changes, this is a new view whose state,
    /// gestures and animations start fresh (a swiped card replaced by the next one).
    /// In a `zstack!`: covers the whole stack without taking part in its size: an overlay, a backdrop, an effect layer.
    pub fn absolute_fill(self) -> View {
        self
    }
    pub fn key(self, value: impl Into<Str>) -> View {
        self
    }
    pub fn align_self(self, value: Align) -> View {
        self
    }
    pub fn align(self, value: Align) -> View {
        self
    }
    /// Makes a `scroll(..)` horizontal.
    pub fn horizontal(self) -> View {
        self
    }
    /// A `list(..)` whose rows move: a long press (0.18 s) lifts a row, the others make room while
    /// it is dragged, and on release `handler` gets `{ from, to }` (`ui.send_with(Ev::Moved)` with
    /// `Moved(Move)`, `struct Move { from: i64, to: i64 }`). App logic reorders its data.
    pub fn on_reorder(self, handler: Handler) -> View {
        self
    }
    /// A `list(..)` as a grid of `columns` equal columns: cells fill the rows left to right and
    /// are built only when they come into view. Header, footer and empty view span the full width.
    pub fn columns(self, columns: u32) -> View {
        self
    }
    /// A horizontal `list(..)` as a grid of `rows` equal rows: cells fill the columns top to
    /// bottom and are built only when they come into view. Put it after `.horizontal()`.
    pub fn rows(self, rows: u32) -> View {
        self
    }
    /// `section_list(..)`: section headers stay at the top while their rows scroll (default `true`).
    pub fn sticky_headers(self, value: bool) -> View {
        self
    }
    /// `list(..)`: `handler` gets the first and last visible row index (`{ first, last }`, `i64`, -1
    /// when no row is visible) whenever they change.
    pub fn on_viewable_items_changed(self, handler: Handler) -> View {
        self
    }
    /// How much of a row (percent, 0 ..= 100) must be visible to count for
    /// `on_viewable_items_changed`; default 0: any part.
    pub fn item_visible_percent_threshold(self, percent: f64) -> View {
        self
    }
    /// `list(..)`: starts scrolled to the row at this index.
    pub fn initial_scroll_index(self, index: u32) -> View {
        self
    }
    /// `list(..)`: rows added before the visible ones do not move what is on screen (chats loading
    /// older messages, feeds loading newer ones above).
    pub fn maintain_visible_content_position(self) -> View {
        self
    }
    /// With `maintain_visible_content_position`: when the list is this close (points) to its start
    /// as rows are added before the visible ones, it scrolls to show them.
    pub fn autoscroll_to_top_threshold(self, value: f64) -> View {
        self
    }
    /// Space between the columns of a grid (`columns`).
    pub fn column_gap(self, value: f64) -> View {
        self
    }
    /// Space between the rows of a grid (`columns`), and around its header and footer.
    pub fn row_gap(self, value: f64) -> View {
        self
    }
    /// A `list(..)` from the end: the first row at the bottom (right when horizontal), new rows
    /// appear there and `on_end_reached` fires at the top. For chats.
    pub fn inverted(self) -> View {
        self
    }
    /// Stops on multiples of the scroll view's size.
    pub fn paging(self) -> View {
        self
    }
    /// Scroll indicators of a `scroll(..)` (default `true`).
    pub fn shows_indicators(self, value: bool) -> View {
        self
    }
    /// A view-model field, visual state or `!ui.busy()`.
    pub fn scroll_enabled(self, value: bool) -> View {
        self
    }
    /// `scroll(..)` / `list(..)`: taps inside leave the keyboard up. By default a tap that no
    /// button, pressable or text field inside takes hides the keyboard.
    pub fn keyboard_persists_taps(self) -> View {
        self
    }
    /// `scroll(..)` / `list(..)`: whether dragging hides the keyboard (default `None`).
    pub fn keyboard_dismiss(self, mode: KeyboardDismiss) -> View {
        self
    }
    /// At most every `scroll_event_throttle` ms (default 100, at least
    /// 50 — scroll offsets do not cross into app logic every frame) and once when scrolling stops.
    pub fn on_scroll(self, handler: Handler) -> View {
        self
    }
    /// The shortest time between two `on_scroll` events, in ms; at least 50.
    pub fn scroll_event_throttle(self, ms: f64) -> View {
        self
    }
    /// The user started dragging the scroll view.
    pub fn on_scroll_begin_drag(self, handler: Handler) -> View {
        self
    }
    /// The user lifted the finger after dragging.
    pub fn on_scroll_end_drag(self, handler: Handler) -> View {
        self
    }
    /// The scroll view keeps moving after the finger is lifted.
    pub fn on_momentum_scroll_begin(self, handler: Handler) -> View {
        self
    }
    /// The scroll view came to rest after momentum.
    pub fn on_momentum_scroll_end(self, handler: Handler) -> View {
        self
    }
    /// The size of the scrolled content changed.
    pub fn on_content_size_change(self, handler: Handler) -> View {
        self
    }
    /// A `scroll(..)` stops on multiples of `points`.
    pub fn snap_to_interval(self, points: f64) -> View {
        self
    }
    /// A `scroll(..)` stops on these offsets (literal numbers).
    pub fn snap_to_offsets(self, offsets: &[f64]) -> View {
        self
    }
    /// Where `snap_to_interval` points sit (default `Start`).
    pub fn snap_to_alignment(self, align: SnapAlign) -> View {
        self
    }
    /// For `snap_to_offsets` (default `true`): `false` scrolls freely before the first offset.
    pub fn snap_to_start(self, value: bool) -> View {
        self
    }
    /// For `snap_to_offsets` (default `true`): `false` scrolls freely after the last offset.
    pub fn snap_to_end(self, value: bool) -> View {
        self
    }
    /// A fling stops at the next snap point, never further.
    pub fn disable_interval_momentum(self) -> View {
        self
    }
    /// How quickly the scroll view stops after a fling.
    pub fn deceleration_rate(self, rate: Deceleration) -> View {
        self
    }
    /// Pull to refresh on a vertical `scroll(..)`.
    pub fn on_refresh(self, handler: Handler) -> View {
        self
    }
    /// Whether the refresh indicator shows (a view-model field, visual state
    /// or `ui.busy()`). Also shows it without a pull.
    pub fn refreshing(self, value: bool) -> View {
        self
    }
    /// The refresh indicator's color.
    pub fn refresh_tint(self, color: Color) -> View {
        self
    }
    /// Text under the refresh indicator (iOS; Android has none).
    pub fn refresh_title(self, title: impl Into<Str>) -> View {
        self
    }
    /// Whether pull to refresh is available.
    pub fn refresh_enabled(self, value: bool) -> View {
        self
    }
    /// Attaches a [`ScrollRef`] to a `scroll(..)`.
    pub fn scroll_ref(self, r: &ScrollRef) -> View {
        self
    }
    /// Initial offset of a `scroll(..)` in points (= dp).
    pub fn content_offset(self, x: f64, y: f64) -> View {
        self
    }
    /// Space around the content of a `scroll(..)`,
    /// inside the scroll range. At rest at the start the offset is `-top` (`-left`); offset 0 is the
    /// content start. Points (= dp), not negative.
    pub fn content_inset(self, top: f64, left: f64, bottom: f64, right: f64) -> View {
        self
    }
    /// Moves the scroll indicators in from
    /// the edges of a `scroll(..)`.
    pub fn scroll_indicator_insets(self, top: f64, left: f64, bottom: f64, right: f64) -> View {
        self
    }
    /// `false` turns off the edge effect (iOS bounce,
    /// Android stretch/glow). Literal `true`/`false`.
    pub fn bounces(self, value: bool) -> View {
        self
    }
    /// Whether the edge effect (along the scroll axis) also shows when the content fits.
    /// Unset: the platform's default. Literal `true`/`false`.
    pub fn always_bounce(self, value: bool) -> View {
        self
    }
    /// Content smaller than the `scroll(..)` is centred along the scroll axis.
    pub fn center_content(self) -> View {
        self
    }
    /// Wrap children onto new lines when the row is full.
    pub fn wrap(self) -> View {
        self
    }
    /// Grow factor along the parent's main axis.
    pub fn flex(self, grow: f64) -> View {
        self
    }
    pub fn width(self, value: f64) -> View {
        self
    }
    pub fn height(self, value: f64) -> View {
        self
    }
    /// Padding on all sides.
    pub fn padding(self, value: f64) -> View {
        self
    }
    /// Horizontal padding (left and right).
    pub fn padding_h(self, value: f64) -> View {
        self
    }
    /// Vertical padding (top and bottom).
    pub fn padding_v(self, value: f64) -> View {
        self
    }
    pub fn background(self, color: Color) -> View {
        self
    }
    /// Each corner its own radius (a chat bubble's tail): top left, top right, bottom right, bottom
    /// left (in points; mirrored right to left with the layout direction on neither platform).
    pub fn corner_radii(self, top_left: f64, top_right: f64, bottom_right: f64, bottom_left: f64) -> View {
        self
    }
    pub fn corner_radius(self, value: f64) -> View {
        self
    }
    /// Text style of a `text(..)`.
    pub fn style(self, style: TextStyle) -> View {
        self
    }
    /// Text color of a `text(..)`.
    pub fn color(self, color: Color) -> View {
        self
    }
    pub fn enabled(self, value: bool) -> View {
        self
    }
    pub fn on_press(self, handler: Handler) -> View {
        self
    }
    /// `button` / `pressable`: held for 0.5 s; the press handler does not run then.
    pub fn on_long_press(self, handler: Handler) -> View {
        self
    }
    /// Any view: two taps in a row.
    pub fn on_double_tap(self, handler: Handler) -> View {
        self
    }
    /// Any view: a quick drag in `direction` (horizontal swipes leave vertical scrolling alone and the
    /// other way round).
    pub fn on_swipe(self, direction: Swipe, handler: Handler) -> View {
        self
    }
    /// Extra touch area around a `pressable`/`button` on every side; layout is unchanged.
    /// Touch areas are always at least 48 × 48 on both platforms.
    pub fn hit_slop(self, value: f64) -> View {
        self
    }
    /// Shape of the touch area of a `pressable`/`button` (default: the rectangle).
    pub fn hit_shape(self, shape: HitShape) -> View {
        self
    }
    /// Opacity while pressed (default 0.7).
    pub fn pressed_opacity(self, value: f64) -> View {
        self
    }
    /// What VoiceOver/TalkBack read instead of the visible content.
    pub fn accessibility_label(self, label: impl Into<Str>) -> View {
        self
    }
    /// Hidden from VoiceOver/TalkBack (decorative content).
    pub fn accessibility_hidden(self) -> View {
        self
    }
    /// Marks a `text(..)` as a heading for VoiceOver/TalkBack navigation.
    /// At most `n` lines; the last ends with "…".
    pub fn max_lines(self, n: u32) -> View {
        self
    }
    /// `**bold**` and `*italic*` inside the text are styled (inline emphasis from data).
    pub fn markdown(self) -> View {
        self
    }
    /// How the lines line up in the text's box (`textAlign`): `.text_align(TextAlign::Center)`.
    pub fn text_align(self, align: TextAlign) -> View {
        self
    }
    /// Upper-case letters in the current language.
    pub fn uppercase(self) -> View {
        self
    }
    /// Extra space between characters, in points.
    pub fn letter_spacing(self, points: f64) -> View {
        self
    }
    /// A line under the text.
    pub fn underline(self) -> View {
        self
    }
    /// A line through the text.
    pub fn strikethrough(self) -> View {
        self
    }
    pub fn heading(self) -> View {
        self
    }
}

/// Vertical flex container.
/// Named `vstack` because `column!` collides with `std::column!`.
#[macro_export]
macro_rules! vstack {
    ($($child:expr),* $(,)?) => { $crate::__container(&[$($child),*]) };
}

/// Horizontal flex container.
#[macro_export]
macro_rules! hstack {
    ($($child:expr),* $(,)?) => { $crate::__container(&[$($child),*]) };
}

/// Children stacked on top of each other, first at the bottom.
#[macro_export]
macro_rules! zstack {
    ($($child:expr),* $(,)?) => { $crate::__container(&[$($child),*]) };
}

/// System tab bar (`TabView` / Material `NavigationBar`): `tabs![tab(sets, tr!("tabs.sets")), ..]`.
#[macro_export]
macro_rules! tabs {
    ($($tab:expr),* $(,)?) => { $crate::__tabs(&[$($tab),*]) };
}

/// Localized string by key from `locales/<lang>.json`; keys are validated by `realnative generate`.
#[macro_export]
macro_rules! tr {
    ($key:literal) => {
        $crate::__tr($key)
    };
}

/// Attribute macros: `#[rn::screen(logic = Type)]`, `#[rn::component]`, `#[rn::native_view]`,
/// `#[rn::platform]`.
pub mod rn {
    pub use realnative_macros::{app, component, fragment, native_view, platform, screen, style, theme};
}

pub mod prelude {
    pub use crate::{
        Align, Animation, TextAlign, App, Capitalize, Color, ColorScheme, Deceleration, Edge, Font, Handler,
        HitShape, Justify, Keyboard, KeyboardDismiss, Resize, ReturnKey, ScrollRef, SnapAlign, State, Str, Swipe,
        Tab, TextStyle, Transition, Ui, View, Weight, asset_image, button, ease_in, ease_in_out,
        ease_out, empty, font, hstack, image, input, linear, list, each, modal, spinner, pressable, progress_bar, rgb, rgba, rn,
        scroll,
        show_if, spring, stack, tab, tabs, text, tr, vstack, zstack,
    };
}
