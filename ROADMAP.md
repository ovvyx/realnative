# Roadmap

RealNative is in **alpha**. This page lists what works, what comes next and what comes later. Dates
are not promised; the order is.

## Alpha (now)

- UI in Rust → SwiftUI and Jetpack Compose: screens, stacks, tabs, sheets, deep links, sign-in gate;
  lists (lazy, refresh, pagination, reorder), scroll views, text input, images (bundled and remote),
  dialogs, gestures, animations, theme and dark mode, fonts, accessibility.
- App logic in Rust: view models and events, async handlers, a query cache with invalidation,
  key-value storage, SQLite, secure storage, timers, navigation from logic.
- Localization with [Locon](https://locon.dev) (CLDR plurals, in-app language switch).
- Optional modules with the platforms' own SDKs: HTTP, storage, local notifications, push (APNs and
  Firebase Cloud Messaging), Sentry, in-app purchases and subscriptions, rating prompt, sign in with
  Google and Apple (both on iOS and Android), clipboard, photo picker and camera, QR and barcode scanning, biometrics (Face ID / Touch ID / BiometricPrompt, secrets and signing keys behind them), maps (Apple and Google on iOS, Google on Android) and location, text recognition,
  text to speech, speech recognition; dates and times (jiff, formatted in the app's language with
  ICU4X, or by the platform with the user's system settings); files (document picker, saving a copy,
  share sheet, opening a file in another app).
- iOS 18+ and Android 7.0+ (API 24); UI tests on both platforms; a fast rebuild-and-verify loop.
- A production app migrated from JavaScript to RealNative runs on both platforms (first releases on
  the way).
- Experimental Linux desktop targets build single-screen apps with GTK 4 or Qt 6 Widgets on Wayland.

## Next

- **Releases**: store builds of the pilot app; release checklist (signing, every Android ABI, R8,
  iOS archive); measurements of start-up time, memory and app size.
- **Publishing**: done for crates.io (`0.1.0-alpha`); `realnative new` works without a framework
  checkout. Next: the Swift package from git tags and the Android runtime from a Maven repository.
- **Documentation site** with a page per integration, and a reference for coding agents.
- **Migration tooling**: a report of what an existing app uses and how each part maps to RealNative.
- **Integrations** (optional modules with the platforms' own SDKs, on both platforms):
  - WebView and in-app browser, haptics, device and network status
  - BottomSheet
  - Slider
  - Form's elements (dropdown, checkboxes, radio buttons, datepicker etc.)
  - PDF viewer
  - Audio player (background playback, lock-screen controls)
  - Video player (full screen, picture in picture)
  - In-app camera view (live preview, photo and video capture, front/back, flash, zoom) and video
    picking and recording; taking a photo with the system camera already ships in `photo_picker`

## Beta

Reached when all of these hold:

- The pilot app, built with RealNative, is live in the App Store and Google Play.
- The API apps use is stable: a breaking change comes with a version bump and a migration note.
- Apps build without a framework checkout: the Swift package from git tags, the Android runtime
  from a Maven repository, the crates from crates.io.
- Every release passes the full test matrix: iOS 18 and the latest iOS, Android 7.0 (API 24) and the
  latest Android.
- The site shows the architecture in one diagram: what the developer writes (Rust logic, Rust UI,
  native views and modules), what is generated from it (SwiftUI, Compose, bindings) and what runs
  where on the device.

## 1.0

- A few months in production after the beta without critical framework bugs.
- Documentation covers every module and component, for people and for coding agents.
- CI builds the examples for both platforms on every commit.

## More platforms, after mobile 1.0

The same approach on each: the UI generated as the platform's own UI code, the logic the same Rust
library, nothing in between at run time.

- **macOS**: SwiftUI (shares most of the iOS runtime).
- **Windows**: WinUI 3.
- **Web**: generated HTML/CSS with the logic compiled to WebAssembly.
- **Linux**: broader UI and platform module coverage for the experimental GTK and Qt targets.

## Integrations, later

Each one an optional module with the platforms' own SDKs, documented and tested on both platforms:

- WebRTC
- SVG Image
- Zoom image
- QR and Barcode generator
- Gradients
- Html renderer
- Markdown renderer
- Background location and geofencing
- Maps without Google services (MapLibre with OpenStreetMap tiles)
- Also considered: background tasks, calendar and contacts, Firebase
  Analytics / Crashlytics / Remote Config, Bluetooth LE, NFC, widgets and Live Activities,
  HealthKit / Health Connect.

## DX

- `realnative dev`: watch and rebuild; previews; `realnative doctor`.
- Diagnostics mapped back to the Rust source of the UI.
- Android builds that run the Rust build for the selected variant (as the iOS scheme does).
