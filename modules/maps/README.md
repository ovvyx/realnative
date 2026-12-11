# maps

The platform's own map: **Apple MapKit** on iOS (no key, no SDK to add) and **Google Maps** on
Android (Maps SDK for Android through Google Maps for Compose). App logic puts markers and circles on
a map and moves its camera; taps, long presses and the visible region come back as events.

## Setup

1. `app-logic/Cargo.toml` (the contract) and `app-ui/Cargo.toml` (the map view):
   ```toml
   maps = { package = "realnative-maps", version = "0.1.0-alpha.12" }
   ```
2. Nothing to pass at startup: the adapter is UI-scoped (created with the UI).
3. Android: a Google Maps API key (below). iOS needs nothing.

### The Google Maps key (Android)

1. In the [Google Cloud console](https://console.cloud.google.com/), pick or create a project. It
   needs a billing account linked; the Maps SDK for Android itself is free of charge (no per-load
   price for mobile maps), see [pricing](https://developers.google.com/maps/billing-and-pricing/pricing).
2. Enable [Maps SDK for Android](https://console.cloud.google.com/apis/library/maps-android-backend.googleapis.com).
3. [Credentials](https://console.cloud.google.com/apis/credentials) → **Create credentials → API
   key**. Restrict it:
   - **Application restrictions → Android apps → Add**: your package name (`applicationId`) and the
     SHA-1 fingerprint of each certificate the app is signed with:
     - debug: `cd native/android && ./gradlew :app:signingReport` (the `debug` variant's SHA1);
     - release with your upload key: the same report, or `keytool -list -v -keystore <file>`;
     - from Google Play: **Play Console → your app → Test and release → App integrity → App signing**,
       the *App signing key certificate* SHA-1 (Play re-signs the app with it).
   - **API restrictions → Restrict key → Maps SDK for Android**.
4. Put the key in `native/android/maps.properties` (git-ignored by apps made with `realnative new`;
   never commit it):
   ```properties
   MAPS_API_KEY=AIza...
   ```
   `native/android/app/build.gradle.kts` reads it into the manifest (`MAPS_API_KEY` placeholder).
   Without the file the app builds and the map shows no tiles; the log then says
   `Authorization failure` with the package and SHA-1 the key must allow.

Google's guide: [Use API keys with the Maps SDK for Android](https://developers.google.com/maps/documentation/android-sdk/get-api-key).

An Android key ends up inside the APK (anyone can read it there): the package and SHA-1 restriction
is what keeps others from using it.

## Use

```rust
// app-ui: the map, named "main"; `vm.shows_me` draws the user's position.
use maps::map_view;
zstack![map_view("main", &vm.provider, vm.shows_me).absolute_fill(), overlay]   // provider "": the platform's map
```

```rust
// app-logic
let m = maps::maps().expect("the UI is shown");
m.move_to("main".into(), maps::Region::around(berlin, 2000.0), false).await?;
m.set_markers("main".into(), vec![maps::Marker { color: Some(0x0F766E), ..maps::Marker::new("1", berlin, "Office") }]).await?;
m.set_circles("main".into(), vec![/* maps::Circle { center, radius_meters, colors, .. } */]).await?;
realnative_logic::spawn(async move {
    while let Ok(e) = m.next_event().await {
        match e {
            maps::MapEvent::LongPressed { coordinate, .. } => { /* add a place */ }
            maps::MapEvent::MarkerTapped { id, .. } => { /* select it */ }
            maps::MapEvent::Tapped { .. } | maps::MapEvent::RegionChanged { .. } => {}
        }
        realnative_logic::notify_ui();
    }
});
```

## What a map can do

- `set_markers`: the platform's pin in a color, or the app's picture (`image`: `assets/images/<name>`)
  with an anchor, rotation, opacity and z-order; `draggable` (a long press lifts it,
  `MapEvent::MarkerDragged` when let go). Title and subtitle show in the callout.
- `set_circles`, `set_polylines` (geodesic or straight), `set_polygons`.
- `set_options(map, MapOptions { .. })`: map type (standard, satellite, hybrid, terrain), traffic, 3D
  buildings, points of interest, compass, scale bar (iOS), the "my location" button, each gesture
  (scroll, zoom, rotate, pitch), zoom limits, an area the center stays in (`bounds`), and `padding`
  for the app's own views over the map.
- `move_to(region)` and `move_camera(Camera { center, zoom, heading, pitch })`, animated or not.
- Events: marker tapped or dragged, map tapped or long-pressed, the region and camera after a move.
- `point_for` / `coordinate_for`: screen points and coordinates; `snapshot`: a PNG of the map (Apple
  Maps draws it without the app's shapes).
- `maps::cluster(&markers, &region, columns)`: close markers as one per area of the screen,
  re-clustered on `RegionChanged` (in Rust: the same on every map); `maps::cluster_ids` reads a
  tapped cluster.

Google Maps on iOS too: the `maps_google` module (`map_view(id, "google", ..)`).

Markers, circles and camera moves for a map not on screen yet wait for it. The map is light or dark
with the app. `shows_user_location` needs the location permission: ask with the `location` module
first, when the user asks for their position.

`Region::around(point, meters)` and `Region::fitting(&points, padding)` make regions.

A complete app: `examples/places` (a map with the user's position, places saved with a long press,
their list by distance).
