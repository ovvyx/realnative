# location

The device's location: the permission, the current position (or a recent one), updates while it
moves, whether location services are on, and geocoding (an address for a point, points for an
address). iOS: **Core Location** and `CLGeocoder`; Android: the system **LocationManager** and
`Geocoder` (no Google Play services needed).

## Setup

1. `app-logic/Cargo.toml`:
   ```toml
   location = { package = "realnative-location", version = "0.1.0-alpha.12" }
   ```
2. Nothing to pass at startup (UI-scoped). The permission text comes from the module
   (`NSLocationWhenInUseUsageDescription`; Android fine and coarse location).

## Use

```rust
let l = location::location().expect("the UI is shown");
// Ask when the user asks for something that needs it ("Show my location"), not at start.
if matches!(l.request_permission().await?, location::LocationPermission::WhileInUse | location::LocationPermission::Always) {
    // A recent position (10 minutes) if there is one, else a fresh one, else any old one.
    let p = location::position(l.as_ref(), location::Accuracy::Balanced, 10 * 60_000, 10_000).await?;
    // p.coordinate, p.accuracy_meters, p.altitude_meters, p.speed, p.course, p.timestamp_ms
}
l.start_updates(location::Accuracy::High, 10.0).await?;   // every 10 m
realnative_logic::spawn(async move {
    while let Ok(p) = l.next_update().await { /* .. */ }
});
let addresses = l.reverse_geocode(coordinate).await?;   // .line(): "Unter den Linden 1, 10117 Berlin"
let places = l.geocode("Brandenburger Tor".into()).await?;
```

Errors: `NotAllowed` (no permission), `ServicesOff` (location off for the device), `Unavailable` (no
fix in time: indoors). `Accuracy::High` is GPS (meters, slow indoors), `Balanced` about 100 m (fast,
also indoors), `Low` about a kilometer. `location::distance_meters(a, b)` measures between points.
Geocoding uses the platform's service and needs the network; some Android devices have none
(`Platform` error).

Not yet: background location and geofences.
