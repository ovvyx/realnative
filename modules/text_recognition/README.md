# text_recognition

On-device text recognition from an image file: Apple **Vision** on iOS, Google **ML Kit** on Android.
Adapters only call the SDK and return raw lines; tokenizing and any other logic belongs in app logic.

## Setup (once)

1. Add the contract crate to `app-logic/Cargo.toml`:
   `text-recognition = { path = "<framework>/modules/text_recognition" }`
2. Pass the adapters when installing the platform:
   - iOS (`native/ios/App/App.swift`): `RealNative.install(Platform(textRecognizer: VisionTextRecognizer()))`
   - Android (`App.onCreate`): `RealNative.install(Platform(textRecognizer = MlKitTextRecognizer(this)))`
3. Use it from app logic:
   ```rust
   let recognizer = text_recognition::text_recognizer().expect("installed by the host app");
   let lines = recognizer.recognize(image_path).await?;
   ```

## Tests
- iOS: the adapter tests (`Tests/`) run against an app's logic library; not wired to the RealNative
  package yet (see ADR-0016).
- Android: `./gradlew :realnative-text_recognition:connectedDebugAndroidTest` in an app's `native/android`, after `realnative build android`.
