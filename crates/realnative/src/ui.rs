//! `Ui`: what a screen can do besides drawing: send events, navigate, keep visual state, show dialogs.

use crate::*;
use std::marker::PhantomData;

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
    /// back navigation, a tab switch or the sheet over it closed). A statement before the view:
    /// `ui.on_appear(ui.send(Ev::Load));`
    pub fn on_appear(&self, handler: Handler) {
        unreachable!("RealNative UI code is never executed")
    }
    /// Runs `handler` each time the screen stops being visible: another screen pushed over it,
    /// another tab, a sheet presented over it, the screen closed. Pairs with [`Ui::on_appear`]:
    /// stop what only makes sense while the screen is seen (speech, a timer). A statement before
    /// the view: `ui.on_disappear(ui.send(Ev::Hidden));`
    pub fn on_disappear(&self, handler: Handler) {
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
    pub fn scroll_to_index_at<I: TryInto<i64>>(
        &self,
        index: I,
        view_position: f64,
        animated: bool,
    ) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// `list(..)`: scrolls to the row whose `id` is `id` (a literal, view-model or row field).
    pub fn scroll_to_id<T: ?Sized>(&self, id: &T, animated: bool) -> Handler {
        unreachable!("RealNative UI code is never executed")
    }
    /// `list(..)`: as [`ScrollRef::scroll_to_id`], the row placed at `view_position` (0 .. 1).
    pub fn scroll_to_id_at<T: ?Sized>(
        &self,
        id: &T,
        view_position: f64,
        animated: bool,
    ) -> Handler {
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
