//! Maps: the platform's map view (`map_view`, a native view) driven from app logic. iOS: Apple
//! MapKit; Android: Google Maps. App logic puts markers on a map and moves its camera
//! ([`Maps`]); taps, long presses and the visible region come back as [`MapEvent`]s.
use realnative::prelude::*;
use realnative::rn;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum MapsError {
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

// Unexpected errors thrown by an adapter arrive as this variant.
impl From<uniffi::UnexpectedUniFFICallbackError> for MapsError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// A point on the earth, in degrees (WGS 84).
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq, Default)]
pub struct Coordinate {
    pub latitude: f64,
    pub longitude: f64,
}

/// What a map shows: its center and how much around it, in degrees.
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq, Default)]
pub struct Region {
    pub center: Coordinate,
    pub latitude_delta: f64,
    pub longitude_delta: f64,
}

impl Region {
    /// A region around `center` about `meters` across (north to south).
    pub fn around(center: Coordinate, meters: f64) -> Self {
        let lat = meters / 111_000.0;
        let lon = lat / center.latitude.to_radians().cos().abs().max(0.01);
        Self { center, latitude_delta: lat, longitude_delta: lon }
    }

    /// The smallest region holding every point, with `padding` (a share of its size) around them.
    pub fn fitting(points: &[Coordinate], padding: f64) -> Option<Self> {
        let first = points.first()?;
        let (mut s, mut n, mut w, mut e) = (first.latitude, first.latitude, first.longitude, first.longitude);
        for p in points {
            s = s.min(p.latitude);
            n = n.max(p.latitude);
            w = w.min(p.longitude);
            e = e.max(p.longitude);
        }
        let k = 1.0 + 2.0 * padding;
        Some(Self {
            center: Coordinate { latitude: (s + n) / 2.0, longitude: (w + e) / 2.0 },
            latitude_delta: ((n - s) * k).max(0.005),
            longitude_delta: ((e - w) * k).max(0.005),
        })
    }
}

/// Where a map looks from: its center, zoom (Google zoom levels: 0 the world, about 15 streets, 20
/// buildings; the same scale on Apple Maps), heading (degrees from north, clockwise) and pitch
/// (degrees from looking straight down).
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq, Default)]
pub struct Camera {
    pub center: Coordinate,
    pub zoom: f64,
    pub heading: f64,
    pub pitch: f64,
}

/// Space at a map's edges covered by the app's own views (a card, a toolbar), in points: the map
/// centers and places its controls inside the rest.
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

/// A point on a map's view, in points (= dp) from its top-left corner.
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq, Default)]
pub struct ScreenPoint {
    pub x: f64,
    pub y: f64,
}

/// A pin on the map: the platform's pin in `color`, or the app's picture `image`.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Marker {
    /// Unique on its map; reported back when the marker is tapped or dragged.
    pub id: String,
    pub coordinate: Coordinate,
    pub title: String,
    /// Shown under the title in the marker's callout; empty: none.
    pub subtitle: String,
    /// The pin's color (0xRRGGBB); `None`: the platform's default.
    pub color: Option<u32>,
    /// An image of the app (`assets/images/<name>.png`) instead of the pin.
    pub image: Option<String>,
    /// The point of the image on the coordinate, as shares of its size (0.5, 1.0: bottom center).
    pub anchor_x: f64,
    pub anchor_y: f64,
    /// The user can move it (a long press lifts it): `MapEvent::MarkerDragged` when let go.
    pub draggable: bool,
    /// Degrees clockwise (a vehicle's heading).
    pub rotation: f64,
    /// 0 transparent .. 1 opaque.
    pub opacity: f64,
    /// Higher is drawn over lower.
    pub z_index: f64,
}

impl Marker {
    /// A pin at `coordinate` with a title: the platform's pin, bottom-center anchored, opaque.
    pub fn new(id: impl Into<String>, coordinate: Coordinate, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            coordinate,
            title: title.into(),
            subtitle: String::new(),
            color: None,
            image: None,
            anchor_x: 0.5,
            anchor_y: 1.0,
            draggable: false,
            rotation: 0.0,
            opacity: 1.0,
            z_index: 0.0,
        }
    }
}

/// A circle on the map: an area around a point (a geofence, a search radius).
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Circle {
    pub id: String,
    pub center: Coordinate,
    pub radius_meters: f64,
    /// The outline (0xAARRGGBB).
    pub stroke_color: u32,
    pub stroke_width: f64,
    /// The inside (0xAARRGGBB; a low alpha keeps the map visible).
    pub fill_color: u32,
}

/// A line through points (a route, a track).
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Polyline {
    pub id: String,
    pub points: Vec<Coordinate>,
    /// 0xAARRGGBB.
    pub color: u32,
    /// In points (= dp).
    pub width: f64,
    /// Follows the earth's curvature (long lines), else straight on the screen.
    pub geodesic: bool,
}

/// A closed area (a zone, a building's outline).
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Polygon {
    pub id: String,
    pub points: Vec<Coordinate>,
    /// 0xAARRGGBB.
    pub stroke_color: u32,
    pub stroke_width: f64,
    /// 0xAARRGGBB.
    pub fill_color: u32,
}

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MapType {
    #[default]
    Standard,
    Satellite,
    /// Satellite with roads and names.
    Hybrid,
    /// Relief shading (Google; Apple Maps shows the standard map in 3D elevation).
    Terrain,
}

/// How a map looks and what the user may do with it.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct MapOptions {
    pub map_type: MapType,
    pub shows_traffic: bool,
    /// 3D buildings when zoomed in.
    pub shows_buildings: bool,
    /// Shops, restaurants, sights.
    pub shows_points_of_interest: bool,
    pub shows_compass: bool,
    /// The scale bar (iOS; Google Maps on Android has none).
    pub shows_scale: bool,
    /// The platform's "my location" button (with `shows_user_location`).
    pub shows_my_location_button: bool,
    pub scroll_enabled: bool,
    pub zoom_enabled: bool,
    pub rotate_enabled: bool,
    /// Tilting into 3D.
    pub pitch_enabled: bool,
    /// Zoom limits (Google zoom levels: 0 the world, about 15 streets, 20 buildings).
    pub min_zoom: Option<f64>,
    pub max_zoom: Option<f64>,
    /// The map's center stays inside this region (a city, a campus); `None`: anywhere.
    pub bounds: Option<Region>,
    pub padding: EdgeInsets,
}

impl Default for MapOptions {
    fn default() -> Self {
        Self {
            map_type: MapType::Standard,
            shows_traffic: false,
            shows_buildings: true,
            shows_points_of_interest: true,
            shows_compass: true,
            shows_scale: false,
            shows_my_location_button: false,
            scroll_enabled: true,
            zoom_enabled: true,
            rotate_enabled: true,
            pitch_enabled: true,
            min_zoom: None,
            max_zoom: None,
            bounds: None,
            padding: EdgeInsets::default(),
        }
    }
}

/// What the user did on a map (`map` is the `id` given to `map_view`).
#[derive(uniffi::Enum, Clone, Debug, PartialEq)]
pub enum MapEvent {
    MarkerTapped { map: String, id: String },
    /// A draggable marker was moved and let go at `coordinate`.
    MarkerDragged { map: String, id: String, coordinate: Coordinate },
    Tapped { map: String, coordinate: Coordinate },
    LongPressed { map: String, coordinate: Coordinate },
    /// The visible region and the camera after the user (or the app) moved the map, once it settles.
    RegionChanged { map: String, region: Region, camera: Camera },
}

/// UI-scoped: the maps are on screen. Markers and camera moves for a map not shown yet wait for it.
#[rn::platform(scope = "ui")]
pub trait Maps: Send + Sync {
    /// Waits for the next event of any map. Call it in a loop while maps are shown.
    async fn next_event(&self) -> Result<MapEvent, MapsError>;
    /// The markers of map `map` (replaces the ones it had).
    async fn set_markers(&self, map: String, markers: Vec<Marker>) -> Result<(), MapsError>;
    /// The circles of map `map` (replaces the ones it had).
    async fn set_circles(&self, map: String, circles: Vec<Circle>) -> Result<(), MapsError>;
    async fn set_polylines(&self, map: String, polylines: Vec<Polyline>) -> Result<(), MapsError>;
    async fn set_polygons(&self, map: String, polygons: Vec<Polygon>) -> Result<(), MapsError>;
    /// How map `map` looks and reacts (`MapOptions::default()` until set).
    async fn set_options(&self, map: String, options: MapOptions) -> Result<(), MapsError>;
    /// Moves map `map` to show `region` (animated or at once).
    async fn move_to(&self, map: String, region: Region, animated: bool) -> Result<(), MapsError>;
    /// Moves map `map`'s camera (center, zoom, heading, pitch).
    async fn move_camera(&self, map: String, camera: Camera, animated: bool) -> Result<(), MapsError>;
    /// Where `coordinate` is on map `map`'s view; `None` when the map is not on screen.
    async fn point_for(&self, map: String, coordinate: Coordinate) -> Result<Option<ScreenPoint>, MapsError>;
    /// The coordinate under `point` of map `map`'s view; `None` when the map is not on screen.
    async fn coordinate_for(&self, map: String, point: ScreenPoint) -> Result<Option<Coordinate>, MapsError>;
    /// A picture of map `map` as it is shown: the path of a PNG in the app's cache (the caller may
    /// delete it). Apple Maps draws the map without the app's markers and shapes.
    async fn snapshot(&self, map: String) -> Result<String, MapsError>;
}

/// The platform's map. `provider`: `"google"` for Google Maps on iOS too (with the `maps_google`
/// module; without it Apple Maps), anything else (`""`) the platform's own: Apple Maps on iOS, Google
/// Maps on Android. `id` names it for [`Maps::set_markers`], [`Maps::set_circles`],
/// [`Maps::move_to`] and its [`MapEvent`]s; `shows_user_location` draws the user's position (the app
/// asks for the location permission first, e.g. with the `location` module). Light or dark with the
/// app. Takes the whole size offered.
#[rn::native_view]
pub fn map_view(id: Str, provider: Str, shows_user_location: bool) -> View;

/// Markers grouped for the visible `region`: those closer than about a `columns`-th of its width share
/// a cluster. A lone marker stays as it is; a group becomes one marker at its center with the id
/// `cluster:<ids joined by ,>` and the title `"<count>"` (style it as the app likes, e.g. another
/// color). Cluster again whenever the region changes (`MapEvent::RegionChanged`); a tapped cluster's
/// ids are in its id, `Region::fitting` of their coordinates zooms into them.
pub fn cluster(markers: &[Marker], region: &Region, columns: u32) -> Vec<Marker> {
    let cell_lon = (region.longitude_delta / columns.max(1) as f64).max(1e-9);
    // Square cells on the screen: latitude degrees are longer away from the equator.
    let cell_lat = cell_lon * region.center.latitude.to_radians().cos().abs().max(0.01);
    let mut cells: std::collections::BTreeMap<(i64, i64), Vec<&Marker>> = std::collections::BTreeMap::new();
    for m in markers {
        let key = ((m.coordinate.latitude / cell_lat).floor() as i64, (m.coordinate.longitude / cell_lon).floor() as i64);
        cells.entry(key).or_default().push(m);
    }
    let mut out = vec![];
    for group in cells.into_values() {
        if let [one] = group.as_slice() {
            out.push((*one).clone());
            continue;
        }
        let n = group.len() as f64;
        let center = Coordinate {
            latitude: group.iter().map(|m| m.coordinate.latitude).sum::<f64>() / n,
            longitude: group.iter().map(|m| m.coordinate.longitude).sum::<f64>() / n,
        };
        let ids: Vec<&str> = group.iter().map(|m| m.id.as_str()).collect();
        out.push(Marker::new(format!("cluster:{}", ids.join(",")), center, group.len().to_string()));
    }
    out
}

/// The marker ids of a cluster's id (`cluster:a,b`), or `None` for a lone marker's id.
pub fn cluster_ids(id: &str) -> Option<Vec<String>> {
    id.strip_prefix("cluster:").map(|rest| rest.split(',').map(String::from).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_around_and_fitting_points() {
        let berlin = Coordinate { latitude: 52.52, longitude: 13.405 };
        let r = Region::around(berlin, 1110.0);
        assert!((r.latitude_delta - 0.01).abs() < 1e-9);
        // Longitude degrees are shorter away from the equator.
        assert!(r.longitude_delta > r.latitude_delta);

        let points = [berlin, Coordinate { latitude: 48.137, longitude: 11.575 }];
        let f = Region::fitting(&points, 0.1).unwrap();
        assert!((f.center.latitude - 50.3285).abs() < 1e-9);
        assert!(f.latitude_delta > 52.52 - 48.137);
        assert_eq!(Region::fitting(&[], 0.1), None);
        // One point: a small region around it, not zero.
        assert!(Region::fitting(&[berlin], 0.1).unwrap().latitude_delta > 0.0);
    }

    #[test]
    fn markers_cluster_by_the_visible_region() {
        let at = |id: &str, lat: f64, lon: f64| Marker::new(id, Coordinate { latitude: lat, longitude: lon }, id);
        let markers = [at("a", 52.5200, 13.4000), at("b", 52.5201, 13.4001), at("c", 52.6, 13.6)];
        // Zoomed out over Berlin: a and b together, c alone.
        let wide = Region::around(Coordinate { latitude: 52.55, longitude: 13.5 }, 40_000.0);
        let out = cluster(&markers, &wide, 8);
        assert_eq!(out.len(), 2);
        let group = out.iter().find(|m| m.id.starts_with("cluster:")).unwrap();
        assert_eq!((group.title.as_str(), cluster_ids(&group.id).unwrap()), ("2", vec!["a".to_string(), "b".to_string()]));
        assert_eq!(cluster_ids("c"), None);
        // Zoomed in: every marker on its own.
        let close = Region::around(Coordinate { latitude: 52.52, longitude: 13.40 }, 30.0);
        assert_eq!(cluster(&markers, &close, 8).len(), 3);
    }
}
