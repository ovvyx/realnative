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
  Firebase Cloud Messaging), Sentry, in-app purchases and subscriptions, rating prompt, clipboard,
  photo picker and camera, text recognition, text to speech, speech recognition.
- iOS 18+ and Android 7.0+ (API 24); UI tests on both platforms; a fast rebuild-and-verify loop.
- A production app migrated from JavaScript to RealNative runs on both platforms (first releases on
  the way).

## Next

- **Releases**: store builds of the pilot app; release checklist (signing, every Android ABI, R8,
  iOS archive); measurements of start-up time, memory and app size.
- **Publishing**: the crates on crates.io (as `0.x` alpha versions), the Swift package from git tags,
  the Android modules from a Maven repository; `realnative new` without a framework checkout.
- **Documentation site** with a page per integration, and a reference for coding agents.
- **Migration tooling**: a report of what an existing app uses and how each part maps to RealNative.

## Integrations, later

Each one an optional module with the platforms' own SDKs, documented and tested on both platforms:

- Biometrics (Face ID / Touch ID, BiometricPrompt)
- Geolocation and geofencing
- Maps (MapKit / Google Maps)
- Dates and times (a Rust crate plus the platforms' locale-aware formatting)
- Files: document picker, share sheet, opening files in other apps
- PDF viewer
- Audio player (background playback, lock-screen controls)
- Video player (full screen, picture in picture)
- WebRTC
- Also considered: camera and barcode scanning, WebView and in-app browser, Sign in with Apple and
  Google, haptics, device and network status, background tasks, calendar and contacts, Firebase
  Analytics / Crashlytics / Remote Config, Bluetooth LE, NFC, widgets and Live Activities,
  HealthKit / Health Connect.

## DX

- `realnative dev`: watch and rebuild; previews; `realnative doctor`.
- Diagnostics mapped back to the Rust source of the UI.
- Android builds that run the Rust build for the selected variant (as the iOS scheme does).
