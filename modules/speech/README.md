# speech

Text to speech with the system voices: **AVSpeechSynthesizer** on iOS, **TextToSpeech** on Android.
For each language the adapter uses the voice chosen for it in the system settings on Android, and
on iOS an installed voice of the same region first, then the higher quality. `speak` completes when the text is spoken or `stop` is called, and returns `false` when the
device has no voice for the language.

## Setup

1. `app-logic/Cargo.toml`: `speech = { path = "<framework>/modules/speech" }`
2. Pass the adapter:
   - iOS: `RealNative.install(Platform(..., speech: SystemSpeech()))`
   - Android: `RealNative.install(Platform(..., speech = SystemSpeech(this)))`
3. Use it from app logic:
   ```rust
   let voice = speech::speech().expect("installed by the host app");
   voice.speak("Guten Morgen".into(), "de-DE".into(), 1.0).await?;
   voice.stop();
   ```
