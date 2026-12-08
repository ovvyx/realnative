# RealNative

**Write native iOS and Android apps once in Rust. Ship 100% native code.**

RealNative is an open-source framework for building mobile apps with a single Rust codebase:

- **UI is written in Rust** (a small, type-checked subset) and compiled at build time into **SwiftUI** and **Jetpack Compose** source code.
- **All app logic lives in Rust** and is called from the generated UI through [UniFFI](https://github.com/mozilla/uniffi-rs) — one call per user action, never per frame.
- **Native iOS/Android libraries are used directly**: a native module is an ordinary Swift package and Gradle module behind a small Rust contract.
- **No runtime in between**: no JavaScript engine, no bridge, no WebView, no custom renderer. The app is a normal Xcode / Android Studio project.
- **Runs on older phones too: iOS 18+ and Android 7.0+ (API 24).** Older and low-end Android phones run the app with nothing extra on top: no JavaScript engine to start, no bridge to cross on every tap or scroll. The UI is plain Jetpack Compose and SwiftUI, the logic is compiled Rust. Both minimum versions are covered by the test suite on every change.
- **The same features on iOS and Android.** A UI property works on both platforms, including ones mobile frameworks often ship for one platform only (for example scroll content insets and centring). The rare exceptions, where one platform's native control has no equivalent, are marked in the docs. The same UI tests run on both platforms.

## See it

<!-- To change the video: edit this file on github.com, drag the new MP4 here, and replace the URL below with the one GitHub inserts. -->


https://github.com/user-attachments/assets/112ffbac-db00-4ef4-a19e-b2f846d11329


The [shop example](examples/shop): 3000 products in lazy grids and lists, shelves that scroll sideways, product pages and a cart. One Rust codebase. Left: an iPhone XR (2018, iOS 18) scrolled by hand, SwiftUI at 60 fps. Right: Android, Jetpack Compose.

On a budget Android phone (ZTE Blade A51, 2 GB of memory) the same shop is on screen in 1.4 s against 2.5 s for its React Native 0.88 / Expo copy, uses 33 MB of memory against 155 MB, and is a 3 MB download against 28 MB (on iOS: a 5 MB app against 40 MB). [How it was measured](https://realnative.dev/compare).

> **Status: alpha.** A real production app runs on RealNative on both platforms: screens, navigation, lists, input, animation, localization, purchases, push, crash reports. APIs still change, and not every component has its full property set yet. See the [roadmap](ROADMAP.md).

## What it looks like

```rust
// app-ui/src/lib.rs — checked by rustc, turned into SwiftUI and Compose by `realnative generate`
use app_logic::{CounterEvent, CounterVm};
use realnative::prelude::*;

#[rn::screen(logic = Counter)]
pub fn counter(vm: &CounterVm, ui: &Ui<CounterEvent>) -> View {
    let details = ui.state(false);                        // purely visual state: no FFI
    vstack![
        text(&vm.greeting).style(TextStyle::Title).heading(),
        text(&vm.label).style(TextStyle::Headline),        // display-ready text from the view model
        hstack![
            button(tr!("counter.increment")).on_press(ui.send(CounterEvent::Increment)).flex(1.0),
            button(tr!("counter.reset")).enabled(vm.can_reset).on_press(ui.send(CounterEvent::Reset)).flex(1.0),
        ]
        .gap(8.0),
        button(tr!("counter.details")).on_press(details.toggle()),
        if details.get() { note(&vm.details) } else { empty() },
    ]
    .gap(16.0)
    .padding(16.0)
}

#[rn::component]                                           // reusable UI, written once in Rust
pub fn note(body: Str) -> View {
    text(body).style(TextStyle::Caption).padding(12.0).background(rgb(0xF3F4F6)).corner_radius(8.0)
}
```

```rust
// app-logic/src/lib.rs — all state, decisions and formatting
#[uniffi::export]
impl Counter {
    pub fn handle(&self, event: CounterEvent) -> CounterVm { /* ... */ }
}
```

Logic in the UI (`format!`, method calls, arithmetic, closures) is a compile-time error pointing at the expression, with a hint to move it into app logic.

Screens look the same on iOS and Android: layout is a flexbox subset (`gap`, `justify`, `align`, `wrap`, `flex`, `padding`) computed by the same algorithm on both platforms, text uses a bundled font with explicit line heights, and built-in components are drawn by RealNative instead of using platform defaults. Every built-in component is accessible (VoiceOver/TalkBack roles, states and labels) and follows the system text size.

## Quick start

Requirements (macOS): Rust (stable, via [rustup](https://rustup.rs)), Xcode 26+, Android Studio with SDK and NDK, and [cargo-ndk](https://github.com/bbqsrc/cargo-ndk) (`cargo install cargo-ndk --locked`). Step by step from a clean Mac: [realnative.dev/docs/getting-started](https://realnative.dev/docs/getting-started).

```sh
cargo install realnative-cli --version 0.1.0-alpha.9   # installs the `realnative` command

realnative new my-app --name MyApp --bundle-id com.example.myapp
cd my-app
realnative run ios                                    # builds Rust + bindings, launches a simulator
realnative run android                                # needs a running emulator
```

The iOS and Android Rust targets come with the app (`rust-toolchain.toml`). To work on the framework
itself, clone this repository and create apps with `cargo run -p realnative-cli -- new ..`: they use
the checkout (`[framework] path` in `realnative.toml`) instead of a released version.

Other commands: `realnative check [--json]` (validate UI and localization), `realnative generate` (write SwiftUI/Compose into `generated/`), `realnative build ios|android [--release]`, `realnative add <module>` (how to use a framework module). `realnative build android --release` builds every Android ABI (32-bit phones included); `./gradlew :app:bundleRelease` then makes the store bundle with the signing configured in the host project.

The generated host projects in `native/ios` and `native/android` are yours: open them in Xcode / Android Studio and configure signing, capabilities and SDKs as usual. RealNative only writes into `generated/` and refuses to overwrite hand-edited generated files.

## Linux desktop on Wayland

RealNative has experimental desktop targets for **GTK 4** and **Qt 6 Widgets**. Both build the same Rust screen and app logic into a Wayland application with native widgets. Try either target from the Counter example using a CLI built from this checkout:

```sh
cd examples/counter
cargo run --manifest-path ../../Cargo.toml -p realnative-cli -- run linux-gtk
cargo run --manifest-path ../../Cargo.toml -p realnative-cli -- run linux-qt
```

Build requirements include Rust, CMake 3.16+, and a C++17 compiler. For GTK, install GTK 4.8+ development files with Wayland support and `pkg-config`. For Qt, install Qt 6.2+ development files for Qt Widgets and the Qt Wayland client plugin. Running either app requires a Wayland session.

`realnative generate --platform linux-gtk` or `--platform linux-qt` writes desktop sources under `generated/<target>/`. Use `realnative build <target> [--release]` to produce an executable and its adjacent `librealnative_widgets.so` under `target/realnative/<target>/<profile>/bin/`. Add `--screen <name>` to generate, build, or run a specific screen.

For a larger app, open the Shop example’s **Product catalog**. It searches the same 3,000-product catalog as the mobile app, with category filters, favorites, and a load-more button.

```sh
cd examples/shop
cargo run --manifest-path ../../Cargo.toml -p realnative-cli -- run linux-gtk --screen catalog
# Or run with Qt Widgets
cargo run --manifest-path ../../Cargo.toml -p realnative-cli -- run linux-qt --screen catalog
```

The desktop targets support one window with stacks, text, buttons, pressable content, single-line inputs, scroll views, lists, progress indicators, reusable components, conditionals, boolean UI state, and synchronous Rust events. Lists create native row widgets for the rows provided by app logic. They support vertical and horizontal scrolling, headers, footers, separators, and empty states. The generator reports unsupported constructs such as grids, section lists, navigation, and async events.

## Repository layout

| Path | Contents |
|---|---|
| `crates/realnative` | UI authoring API (type-checked stubs) |
| `crates/realnative-macros` | `#[rn::screen]`, `#[rn::platform]` (validation and contract glue; never write files) |
| `crates/realnative-ir` | UI parser/validator shared by the macros and the CLI |
| `crates/realnative-cli` | the `realnative` command and the SwiftUI/Compose generators |
| `RealNative/` | the `RealNative` Swift package (links to the runtime and the modules' iOS sources) |
| `runtime/` | support code used by generated screens (Swift sources of `RealNativeRuntime`, Android module), flex layout conformance cases, bundled Inter font (OFL) |
| `templates/app` | template used by `realnative new` |
| `modules/` | optional framework modules (Rust contract + iOS + Android adapters, shipped UniFFI bindings): `http`, `storage`, `notifications`, `push`, `firebase_push`, `sentry`, `purchases`, `review`, `google_sign_in`, `apple_sign_in`, `clipboard`, `photo_picker`, `barcode_scanner`, `biometrics`, `system_format`, `files`, `maps`, `maps_google`, `location`, `text_recognition`, `speech`, `speech_recognition`; view modules (SwiftUI and Compose views, no adapters): `cards`; pure Rust: `datetime` (jiff + ICU4X formatting) |
| `examples/counter` | minimal example app |
| `examples/showcase` | playground for built-in views: a scrolling page with buttons, UI tests on both platforms |
| `examples/scan` | photo → on-device text recognition → words, with end-to-end UI tests on both platforms |
| `examples/documents` | files: a note saved as a file, shared, exported, imported back and opened in a viewer; UI tests on both platforms through the system sheets |
| `examples/vault` | biometrics: an app lock, a note kept as a secret, a signing key verified in Rust; UI tests on both platforms |
| `examples/timezones` | dates and times: a meeting across five time zones and a clock change, formatted in the app's language (ICU4X) and by the system settings; UI tests on both platforms |

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
