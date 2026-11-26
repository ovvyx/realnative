# Scan example

Pick a photo, recognize its text on device, show the distinct words.

- `app-logic` (Rust): the whole flow — `async fn handle` asks the `PhotoPicker` contract for an image,
  passes it to the `TextRecognizer` contract, turns the lines into sorted distinct words.
- `app-ui` (Rust): one screen; `ui.busy()` disables the button while the scan runs.
- `native_modules/photo_picker`: UI-scoped contract — `PHPickerViewController` / Android Photo Picker.
- `native_modules/text_recognition`: Apple Vision / Google ML Kit.

Created with `realnative new`, `realnative add photo_picker`, `realnative add text_recognition`.

## Run

```sh
realnative run ios
realnative run android      # with a running emulator
```

## End-to-end UI tests

The tests pick the newest photo in the library, so add `test-assets/words.png` first:

```sh
# iOS simulator
xcrun simctl addmedia booted test-assets/words.png
xcodebuild test -project native/ios/App.xcodeproj -scheme App -destination 'platform=iOS Simulator,name=iPhone Air' -only-testing:AppUITests

# Android emulator
adb push test-assets/words.png /sdcard/Pictures/ && adb shell content call --uri content://media --method scan_volume --arg external_primary
cd native/android && ./gradlew :app:connectedDebugAndroidTest
```
