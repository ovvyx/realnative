# clipboard

The system clipboard: **UIPasteboard** on iOS, **ClipboardManager** on Android. Plain text only.

## Setup

1. `app-logic/Cargo.toml`: `clipboard = { path = "<framework>/modules/clipboard" }`
2. Pass the adapter:
   - iOS: `RealNative.install(Platform(..., clipboard: SystemClipboard()))`
   - Android: `RealNative.install(Platform(..., clipboard = SystemClipboard(this)))`
3. Use it from app logic:
   ```rust
   let clipboard = clipboard::clipboard().expect("installed by the host app");
   clipboard.set_text("Guten Morgen".into());
   ```

Android 13 and later show their own "Copied" notice after `set_text`; iOS shows nothing, so show your
own confirmation there if the app needs one. Reading with `text()` may show the system's paste
notice (iOS 16+, Android 12+).
