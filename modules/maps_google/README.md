# maps_google

Google Maps on iOS for the `maps` module (Google Maps SDK for iOS 11.4.0, a Swift package of its
own: only apps that use this module download it). With it, `map_view(id, "google", ..)` draws Google
Maps on iOS as on Android; markers, shapes, camera and events stay the same (`maps::maps()`).
Without it (or without a key) the same call draws Apple Maps.

## Setup

1. iOS only, in `app-logic/Cargo.toml`:
   ```toml
   [target.'cfg(target_os = "ios")'.dependencies]
   maps-google = { package = "realnative-maps-google", version = "0.1.0-alpha.10" }
   ```
2. A key for the Maps SDK for iOS (separate from the Android one: a key has one kind of app
   restriction):
   - enable [Maps SDK for iOS](https://console.cloud.google.com/apis/library/maps-ios-backend.googleapis.com);
   - [Credentials](https://console.cloud.google.com/apis/credentials) → **Create credentials → API
     key** → **Application restrictions → iOS apps**: your bundle id; **API restrictions**: Maps SDK
     for iOS.
3. Put it in `native/ios/Config/Local.xcconfig` (git-ignored, never committed):
   ```
   GOOGLE_MAPS_IOS_API_KEY = AIza...
   ```
   The module adds `GoogleMapsAPIKey = $(GOOGLE_MAPS_IOS_API_KEY)` to the generated Info.plist and
   hands it to the SDK at start.
4. In app logic, the provider for `map_view`:
   ```rust
   #[cfg(target_os = "ios")]
   let provider = maps_google::provider().await;   // "google" when the module has its key, else ""
   #[cfg(not(target_os = "ios"))]
   let provider = String::new();                    // Android: Google Maps anyway
   ```
