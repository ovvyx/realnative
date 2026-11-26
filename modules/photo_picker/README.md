# photo_picker

Lets the user pick one image: `PHPickerViewController` on iOS, the Android Photo Picker
(`PickVisualMedia`) on Android. Both run out of process, so no photo-library permission is needed.

`take_photo()` opens the camera: `UIImagePickerController` on iOS (the app's Info.plist needs
`NSCameraUsageDescription`; the simulator has no camera and returns an error), the system camera app
(`TakePicture`) on Android, writing into the app's cache through the module's own `FileProvider` (no
CAMERA permission as long as the app does not declare it).

This is a **UI-scoped** contract (`#[rn::platform(scope = "ui")]`): the adapter needs the visible UI,
so the generated root view creates it (`makePhotoPicker()` / `rememberPhotoPicker()`) and installs it
while the UI exists. There is nothing to pass to `Platform`.

## Setup (once)

1. Add the contract crate to `app-logic/Cargo.toml`:
   `photo-picker = { path = "<framework>/modules/photo_picker" }`
2. Use it from an `async fn handle` in app logic:
   ```rust
   let picker = photo_picker::photo_picker().expect("installed by the root view");
   match picker.pick_image().await {
       Ok(Some(path)) => { /* a copy of the image in the temporary/cache directory */ }
       Ok(None) => { /* cancelled */ }
       Err(e) => { /* show an error */ }
   }
   // The camera, the same way:
   let photo = picker.take_photo().await;
   ```

Known limitation: if the Android activity is recreated while the picker is open (rotation), the pick
ends as cancelled.

## Tests
- iOS: the adapter tests (`Tests/`) run against an app's logic library; not wired to the RealNative
  package yet (see ADR-0016).
- Android: `./gradlew :realnative-photo_picker:connectedDebugAndroidTest` in an app's `native/android`, after `realnative build android`.
