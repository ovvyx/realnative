//! The device's location: the permission, the current position (or a recent one), updates while it
//! moves, whether location services are on, and geocoding (an address for a point, points for an
//! address). iOS: Core Location; Android: the system `LocationManager` and `Geocoder` (no Google Play
//! services needed).
use realnative::rn;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum LocationError {
    /// The user has not allowed the location (or turned it off for the app).
    #[error("location not allowed")]
    NotAllowed,
    /// Location services are off for the whole device.
    #[error("location services are off")]
    ServicesOff,
    /// No position in time (indoors, no signal).
    #[error("no position available")]
    Unavailable,
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

// Unexpected errors thrown by an adapter arrive as this variant.
impl From<uniffi::UnexpectedUniFFICallbackError> for LocationError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocationPermission {
    /// Not asked yet: `request_permission` shows the system prompt.
    NotDetermined,
    /// Refused (or restricted): only the system settings change it.
    Denied,
    /// While the app is in use.
    WhileInUse,
    /// Also in the background.
    Always,
}

/// How precise a position must be: finer costs time and battery.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accuracy {
    /// GPS: a few meters, needs the sky; slow indoors.
    High,
    /// About 100 m (Wi-Fi and cells): fast, also indoors.
    Balanced,
    /// About a kilometer: the cheapest.
    Low,
}

#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq, Default)]
pub struct Coordinate {
    pub latitude: f64,
    pub longitude: f64,
}

/// A position of the device.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Position {
    pub coordinate: Coordinate,
    /// Radius of uncertainty, in meters.
    pub accuracy_meters: f64,
    /// Meters above sea level, when known.
    pub altitude_meters: Option<f64>,
    /// Meters per second, when moving and known.
    pub speed: Option<f64>,
    /// Direction of travel in degrees from north, when moving and known.
    pub course: Option<f64>,
    /// When it was measured, Unix milliseconds.
    pub timestamp_ms: i64,
}

/// An address found for a point, as the platform gives it (empty when unknown).
#[derive(uniffi::Record, Clone, Debug, PartialEq, Default)]
pub struct Address {
    /// A place name (a building, a point of interest) or the street with its number.
    pub name: String,
    pub street: String,
    pub house_number: String,
    pub postal_code: String,
    pub city: String,
    pub region: String,
    pub country: String,
    /// ISO 3166-1 alpha-2 ("DE").
    pub country_code: String,
    pub coordinate: Coordinate,
}

/// UI-scoped: asking for the permission needs the visible UI.
#[rn::platform(scope = "ui")]
pub trait Location: Send + Sync {
    async fn permission(&self) -> Result<LocationPermission, LocationError>;
    /// The system prompt when not asked yet (while in use); the answer, or the state as it is.
    async fn request_permission(&self) -> Result<LocationPermission, LocationError>;
    /// Location services are on for the device.
    async fn services_enabled(&self) -> Result<bool, LocationError>;
    /// A fresh position, within `timeout_ms`.
    async fn current_position(&self, accuracy: Accuracy, timeout_ms: u32) -> Result<Position, LocationError>;
    /// The last position the system knows, if not older than `max_age_ms` (instant, no new fix).
    async fn last_known_position(&self, max_age_ms: u32) -> Result<Option<Position>, LocationError>;
    /// Starts reporting positions (`next_update`) whenever the device moved `distance_meters`.
    async fn start_updates(&self, accuracy: Accuracy, distance_meters: f64) -> Result<(), LocationError>;
    /// Waits for the next position while updates run (`Unavailable` once stopped).
    async fn next_update(&self) -> Result<Position, LocationError>;
    async fn stop_updates(&self) -> Result<(), LocationError>;
    /// Addresses at a point, the closest first (the platform's geocoder; needs the network).
    async fn reverse_geocode(&self, coordinate: Coordinate) -> Result<Vec<Address>, LocationError>;
    /// Places matching an address or a place name.
    async fn geocode(&self, query: String) -> Result<Vec<Address>, LocationError>;
}

/// A position recent enough for a map or a "near me" list, else a fresh one: the last known when it
/// is not older than `max_age_ms`, otherwise `current_position`; when no fix comes in time, the last
/// known of any age. What apps usually want from "where am I".
pub async fn position(
    location: &dyn Location,
    accuracy: Accuracy,
    max_age_ms: u32,
    timeout_ms: u32,
) -> Result<Position, LocationError> {
    if let Ok(Some(p)) = location.last_known_position(max_age_ms).await {
        return Ok(p);
    }
    match location.current_position(accuracy, timeout_ms).await {
        Err(LocationError::Unavailable) => match location.last_known_position(u32::MAX).await {
            Ok(Some(p)) => Ok(p),
            _ => Err(LocationError::Unavailable),
        },
        other => other,
    }
}

/// Meters between two points (great-circle distance).
pub fn distance_meters(a: Coordinate, b: Coordinate) -> f64 {
    let r = 6_371_000.0;
    let (la1, la2) = (a.latitude.to_radians(), b.latitude.to_radians());
    let dla = la2 - la1;
    let dlo = (b.longitude - a.longitude).to_radians();
    let h = (dla / 2.0).sin().powi(2) + la1.cos() * la2.cos() * (dlo / 2.0).sin().powi(2);
    2.0 * r * h.sqrt().asin()
}

impl Address {
    /// One line: "Unter den Linden 1, 10117 Berlin".
    pub fn line(&self) -> String {
        let street = [self.street.as_str(), self.house_number.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ");
        let place = [self.postal_code.as_str(), self.city.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ");
        let first = if street.is_empty() { self.name.clone() } else { street };
        [first, place].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn distances() {
        let berlin = Coordinate { latitude: 52.52, longitude: 13.405 };
        let munich = Coordinate { latitude: 48.137, longitude: 11.575 };
        let d = distance_meters(berlin, munich);
        assert!((d - 504_000.0).abs() < 2_000.0, "{d}");
        assert_eq!(distance_meters(berlin, berlin), 0.0);
    }

    #[test]
    fn address_lines() {
        let a = Address { street: "Unter den Linden".into(), house_number: "1".into(), postal_code: "10117".into(), city: "Berlin".into(), ..Default::default() };
        assert_eq!(a.line(), "Unter den Linden 1, 10117 Berlin");
        let b = Address { name: "Brandenburger Tor".into(), city: "Berlin".into(), ..Default::default() };
        assert_eq!(b.line(), "Brandenburger Tor, Berlin");
    }

    struct Fake {
        last: Option<Position>,
        current: Result<Position, ()>,
        asked_max_age: Mutex<Vec<u32>>,
    }

    fn at(t: i64) -> Position {
        Position { coordinate: Coordinate::default(), accuracy_meters: 50.0, altitude_meters: None, speed: None, course: None, timestamp_ms: t }
    }

    #[async_trait::async_trait]
    impl Location for Fake {
        async fn permission(&self) -> Result<LocationPermission, LocationError> { Ok(LocationPermission::WhileInUse) }
        async fn request_permission(&self) -> Result<LocationPermission, LocationError> { Ok(LocationPermission::WhileInUse) }
        async fn services_enabled(&self) -> Result<bool, LocationError> { Ok(true) }
        async fn current_position(&self, _: Accuracy, _: u32) -> Result<Position, LocationError> {
            self.current.clone().map_err(|_| LocationError::Unavailable)
        }
        async fn last_known_position(&self, max_age_ms: u32) -> Result<Option<Position>, LocationError> {
            self.asked_max_age.lock().unwrap().push(max_age_ms);
            // The fake's last fix is 20 minutes old.
            Ok(self.last.clone().filter(|_| max_age_ms >= 20 * 60_000))
        }
        async fn start_updates(&self, _: Accuracy, _: f64) -> Result<(), LocationError> { Ok(()) }
        async fn next_update(&self) -> Result<Position, LocationError> { Err(LocationError::Unavailable) }
        async fn stop_updates(&self) -> Result<(), LocationError> { Ok(()) }
        async fn reverse_geocode(&self, _: Coordinate) -> Result<Vec<Address>, LocationError> { Ok(vec![]) }
        async fn geocode(&self, _: String) -> Result<Vec<Address>, LocationError> { Ok(vec![]) }
    }

    #[test]
    fn position_prefers_recent_then_fresh_then_any() {
        let block = |f: Fake| pollster::block_on(async move { position(&f, Accuracy::Balanced, 10 * 60_000, 5_000).await });
        // Too old for 10 minutes: a fresh one.
        let p = block(Fake { last: Some(at(1)), current: Ok(at(2)), asked_max_age: Mutex::new(vec![]) }).unwrap();
        assert_eq!(p.timestamp_ms, 2);
        // No fresh fix (indoors): the old one rather than nothing.
        let p = block(Fake { last: Some(at(1)), current: Err(()), asked_max_age: Mutex::new(vec![]) }).unwrap();
        assert_eq!(p.timestamp_ms, 1);
        assert!(matches!(block(Fake { last: None, current: Err(()), asked_max_age: Mutex::new(vec![]) }), Err(LocationError::Unavailable)));
    }
}
