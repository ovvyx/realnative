# speech_recognition

Speech to text with the system recognizer: **SFSpeechRecognizer** (microphone through
**AVAudioEngine**) on iOS, **android.speech.SpeechRecognizer** on Android. The transcription is
reported while the user speaks; `listen` returns the final text.

UI-scoped (asking for the microphone needs the visible UI): the generated root view creates the
adapter, no host setup.

## Setup

1. `app-logic/Cargo.toml`: `speech-recognition = { path = "<framework>/modules/speech_recognition" }`
2. Permission texts: the module adds `NSMicrophoneUsageDescription` and
   `NSSpeechRecognitionUsageDescription` (generic English) and `RECORD_AUDIO`; set your own texts in
   the app's Info.plist.
3. Use it from app logic:
   ```rust
   let recognizer = speech_recognition::speech_recognizer().expect("the UI is shown");
   if recognizer.request_permission().await? {
       let transcript = speech_recognition::Transcript::new(|text| { /* show it */ });
       let text = recognizer.listen("de-DE".into(), transcript).await?;
   }
   // From another task: recognizer.stop().await ends listening; `listen` returns what was heard.
   ```

Pauses and time limits are the app's: call `stop()` after the silence you want (the platforms also
end on their own after a longer silence).

On Android 11+ the app must declare the recognition service in its manifest `<queries>`; the module's
manifest does that.
