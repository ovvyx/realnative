//! App logic of Places: a map with the user's position, places saved with a long press (named by
//! their address), a place's card with a circle around it, and the list of places by distance.
//! Places stay on the device.
use locon::t;
use location::{Accuracy, LocationError};
use maps::{Circle, Coordinate, EdgeInsets, MapEvent, MapOptions, MapType, Marker, Polyline, Region};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

uniffi::setup_scaffolding!();
// Localization (Locon): locales/*.json embedded; the UI reads its strings from here.
realnative_l10n::setup!(source = "en");
// `realnative_logic::notify_ui()`: map events and addresses reach the visible screens.
realnative_logic::setup!();

/// The map on the explore screen (`map_view("main", ..)`).
const MAP: &str = "main";
const PLACES_KEY: &str = "places";
/// The circle around the selected place.
const RADIUS_METERS: f64 = 150.0;
/// Where the map starts without places or a position.
const START: Coordinate = Coordinate { latitude: 52.5163, longitude: 13.3777 };
const PLACE_COLOR: u32 = 0x0F766E;
const SELECTED_COLOR: u32 = 0xDC2626;
const CLUSTER_COLOR: u32 = 0x7C3AED;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Place {
    id: u64,
    name: String,
    address: String,
    latitude: f64,
    longitude: f64,
}

impl Place {
    fn coordinate(&self) -> Coordinate {
        Coordinate { latitude: self.latitude, longitude: self.longitude }
    }
}

#[derive(Default)]
struct State {
    places: Option<Vec<Place>>,
    selected: Option<u64>,
    /// The user's last position (shown on the map once known).
    me: Option<Coordinate>,
    status: String,
    /// The map's provider: Google Maps on both platforms when it can draw on iOS.
    provider: String,
    map_type: MapType,
    /// The visible region (for clustering), once the map reported it.
    region: Option<Region>,
}

static STATE: Mutex<State> = Mutex::new(State { places: None, selected: None, me: None, status: String::new(), provider: String::new(), map_type: MapType::Standard, region: None });
static LISTENING: AtomicBool = AtomicBool::new(false);

fn with<R>(f: impl FnOnce(&mut State, &mut Vec<Place>) -> R) -> R {
    let mut st = STATE.lock().unwrap();
    let mut places = st.places.take().unwrap_or_else(|| storage::kv().ok().and_then(|kv| kv.get(PLACES_KEY)).unwrap_or_default());
    let r = f(&mut st, &mut places);
    st.places = Some(places);
    r
}

fn save(places: &[Place]) {
    if let Ok(kv) = storage::kv() {
        let _ = kv.set(PLACES_KEY, places);
    }
}

/// "350 m", "4.2 km".
fn distance_label(meters: f64) -> String {
    if meters < 1000.0 {
        t!("{n} m", n = (meters / 10.0).round() as u64 * 10)
    } else {
        t!("{n} km", n = format!("{:.1}", meters / 1000.0))
    }
}

fn distance_from_me(st: &State, p: &Place) -> Option<f64> {
    let me = st.me?;
    Some(location::distance_meters(
        location::Coordinate { latitude: me.latitude, longitude: me.longitude },
        location::Coordinate { latitude: p.latitude, longitude: p.longitude },
    ))
}

/// The map's markers and the selected place's circle, as app logic has them.
async fn show_on_map() {
    let Some(m) = maps::maps() else { return };
    let (markers, circles, route, map_type) = with(|st, places| {
        let markers: Vec<Marker> = places
            .iter()
            .map(|p| Marker {
                subtitle: p.address.clone(),
                color: Some(if st.selected == Some(p.id) { SELECTED_COLOR } else { PLACE_COLOR }),
                // A long press lifts a place to move it.
                draggable: true,
                ..Marker::new(p.id.to_string(), p.coordinate(), p.name.clone())
            })
            .collect();
        // Close places grouped while zoomed out (the selected one always on its own).
        let markers = match &st.region {
            Some(r) => {
                let (selected, rest): (Vec<Marker>, Vec<Marker>) =
                    markers.into_iter().partition(|m| Some(m.id.as_str()) == st.selected.map(|s| s.to_string()).as_deref());
                let mut out = maps::cluster(&rest, r, 6);
                for m in &mut out {
                    if maps::cluster_ids(&m.id).is_some() {
                        m.color = Some(CLUSTER_COLOR);
                        m.subtitle = t!("Tap to zoom in");
                    }
                }
                out.extend(selected);
                out
            }
            None => markers,
        };
        let circles: Vec<Circle> = places
            .iter()
            .filter(|p| st.selected == Some(p.id))
            .map(|p| Circle {
                id: p.id.to_string(),
                center: p.coordinate(),
                radius_meters: RADIUS_METERS,
                stroke_color: 0xFFDC2626,
                stroke_width: 2.0,
                fill_color: 0x33DC2626,
            })
            .collect();
        // The places in the order they were saved, joined by a line.
        let route: Vec<Polyline> = if places.len() > 1 {
            vec![Polyline { id: "route".into(), points: places.iter().map(Place::coordinate).collect(), color: 0xCC0F766E, width: 4.0, geodesic: true }]
        } else {
            vec![]
        };
        (markers, circles, route, (st.map_type, st.selected.is_some()))
    });
    let (map_type, card) = map_type;
    // The card covers the bottom of the map: the map centers above it.
    let padding = EdgeInsets { top: 72.0, bottom: if card { 220.0 } else { 80.0 }, ..EdgeInsets::default() };
    let _ = m.set_options(MAP.into(), MapOptions { map_type, shows_scale: true, padding, ..MapOptions::default() }).await;
    let _ = m.set_polylines(MAP.into(), route).await;
    let _ = m.set_markers(MAP.into(), markers).await;
    let _ = m.set_circles(MAP.into(), circles).await;
}

/// A place at `c`, named by its address when the geocoder finds one.
async fn add_place(c: Coordinate) {
    let address = match location::location() {
        Some(l) => l
            .reverse_geocode(location::Coordinate { latitude: c.latitude, longitude: c.longitude })
            .await
            .ok()
            .and_then(|a| a.into_iter().next()),
        None => None,
    };
    let (name, line) = match &address {
        Some(a) => {
            let line = a.line();
            let name = if !a.name.is_empty() && a.name != a.house_number { a.name.clone() } else { line.clone() };
            (name, line)
        }
        None => (t!("Place"), format!("{:.5}, {:.5}", c.latitude, c.longitude)),
    };
    with(|st, places| {
        let id = places.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        places.push(Place { id, name, address: line, latitude: c.latitude, longitude: c.longitude });
        st.selected = Some(id);
        st.status.clear();
        save(places);
    });
}

/// A place moved by dragging: its new coordinate and address.
async fn move_place(id: &str, c: Coordinate) {
    let Ok(id) = id.parse::<u64>() else { return };
    let address = match location::location() {
        Some(l) => l.reverse_geocode(location::Coordinate { latitude: c.latitude, longitude: c.longitude }).await.ok().and_then(|a| a.into_iter().next()),
        None => None,
    };
    with(|st, places| {
        if let Some(p) = places.iter_mut().find(|p| p.id == id) {
            p.latitude = c.latitude;
            p.longitude = c.longitude;
            if let Some(a) = &address {
                p.address = a.line();
            }
            st.selected = Some(id);
            save(places);
        }
    });
}

/// Reads the maps' events for the whole app (once).
fn listen() {
    if LISTENING.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some(m) = maps::maps() else {
        LISTENING.store(false, Ordering::SeqCst);
        return;
    };
    realnative_logic::spawn(async move {
        while let Ok(e) = m.next_event().await {
            match e {
                MapEvent::LongPressed { coordinate, .. } => add_place(coordinate).await,
                MapEvent::MarkerTapped { id, .. } => match maps::cluster_ids(&id) {
                    // A cluster: zoom into its places.
                    Some(ids) => {
                        let region = with(|_, places| {
                            let points: Vec<Coordinate> = places.iter().filter(|p| ids.contains(&p.id.to_string())).map(Place::coordinate).collect();
                            Region::fitting(&points, 0.3)
                        });
                        if let Some(r) = region {
                            let _ = m.move_to(MAP.into(), r, true).await;
                        }
                    }
                    None => with(|st, _| st.selected = id.parse().ok()),
                },
                MapEvent::MarkerDragged { id, coordinate, .. } => move_place(&id, coordinate).await,
                MapEvent::Tapped { .. } => with(|st, _| st.selected = None),
                MapEvent::RegionChanged { region, .. } => with(|st, _| st.region = Some(region)),
            }
            show_on_map().await;
            realnative_logic::notify_ui();
        }
        LISTENING.store(false, Ordering::SeqCst);
    });
}

// ---------------------------------------------------------------------------------------------
// The map

#[derive(uniffi::Record, Clone, Debug, PartialEq, Default)]
pub struct ExploreVm {
    /// `map_view`'s provider.
    pub provider: String,
    /// The user's position is drawn (the permission is given).
    pub shows_me: bool,
    pub has_selected: bool,
    pub selected_name: String,
    pub selected_address: String,
    /// "350 m away", or empty before the position is known.
    pub selected_distance: String,
    pub has_distance: bool,
    pub hint: String,
    pub has_hint: bool,
    pub status: String,
    pub has_status: bool,
    /// "Satellite": what the map-type button switches to.
    pub next_map_type: String,
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum ExploreEvent {
    Appeared,
    NextMapType,
    LocateMe,
    RemoveSelected,
    CloseCard,
}

#[derive(uniffi::Object, Default)]
pub struct Explore;

#[uniffi::export]
impl Explore {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self
    }

    pub fn view(&self) -> ExploreVm {
        let vm = with(|st, places| {
            let selected = st.selected.and_then(|id| places.iter().find(|p| p.id == id));
            ExploreVm {
                provider: st.provider.clone(),
                shows_me: st.me.is_some(),
                has_selected: selected.is_some(),
                selected_name: selected.map(|p| p.name.clone()).unwrap_or_default(),
                selected_address: selected.map(|p| p.address.clone()).unwrap_or_default(),
                selected_distance: selected
                    .and_then(|p| distance_from_me(st, p))
                    .map(|d| t!("{distance} away", distance = distance_label(d)))
                    .unwrap_or_default(),
                hint: if places.is_empty() { t!("Press and hold on the map to save a place") } else { String::new() },
                has_status: !st.status.is_empty(),
                status: st.status.clone(),
                ..Default::default()
            }
        });
        let next_map_type = match next(STATE.lock().unwrap().map_type) {
            MapType::Standard => t!("Standard"),
            MapType::Satellite => t!("Satellite"),
            MapType::Hybrid => t!("Hybrid"),
            MapType::Terrain => t!("Terrain"),
        };
        ExploreVm { has_distance: !vm.selected_distance.is_empty(), has_hint: !vm.hint.is_empty(), next_map_type, ..vm }
    }

    pub async fn handle(&self, event: ExploreEvent) -> ExploreVm {
        match event {
            ExploreEvent::Appeared => {
                // Google Maps on iOS when the module and its key are there.
                #[cfg(target_os = "ios")]
                {
                    // UI tests check each map: PLACES_MAP_PROVIDER = "apple" | "google".
                    let provider = match std::env::var("PLACES_MAP_PROVIDER").as_deref() {
                        Ok("apple") => String::new(),
                        _ => maps_google::provider().await,
                    };
                    with(|st, _| st.provider = provider);
                }
                listen();
                // The map starts at the places, else at the user's last known position, else the start.
                let first = with(|_, places| Region::fitting(&places.iter().map(Place::coordinate).collect::<Vec<_>>(), 0.2));
                let region = first.unwrap_or(Region::around(START, 3000.0));
                if let Some(m) = maps::maps() {
                    let _ = m.move_to(MAP.into(), region, false).await;
                }
                show_on_map().await;
            }
            ExploreEvent::LocateMe => locate_me().await,
            ExploreEvent::NextMapType => {
                with(|st, _| st.map_type = next(st.map_type));
                show_on_map().await;
            }
            ExploreEvent::RemoveSelected => {
                with(|st, places| {
                    if let Some(id) = st.selected.take() {
                        places.retain(|p| p.id != id);
                        save(places);
                    }
                });
                show_on_map().await;
            }
            ExploreEvent::CloseCard => {
                with(|st, _| st.selected = None);
                show_on_map().await;
            }
        }
        self.view()
    }
}

fn next(t: MapType) -> MapType {
    match t {
        MapType::Standard => MapType::Satellite,
        MapType::Satellite => MapType::Hybrid,
        MapType::Hybrid => MapType::Terrain,
        MapType::Terrain => MapType::Standard,
    }
}

/// Asks for the location (only now: the user asked for it), then shows the user on the map.
async fn locate_me() {
    let Some(l) = location::location() else { return };
    let status = match l.request_permission().await {
        Ok(location::LocationPermission::WhileInUse | location::LocationPermission::Always) => {
            match location::position(l.as_ref(), Accuracy::Balanced, 10 * 60_000, 10_000).await {
                Ok(p) => {
                    let me = Coordinate { latitude: p.coordinate.latitude, longitude: p.coordinate.longitude };
                    with(|st, _| st.me = Some(me));
                    if let Some(m) = maps::maps() {
                        let _ = m.move_to(MAP.into(), Region::around(me, 1500.0), true).await;
                    }
                    String::new()
                }
                Err(LocationError::ServicesOff) => t!("Location services are off: turn them on in the system settings"),
                Err(_) => t!("No position right now: try again outside"),
            }
        }
        _ => t!("Location is not allowed: allow it in the system settings"),
    };
    with(|st, _| st.status = status);
}

// ---------------------------------------------------------------------------------------------
// The list

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct PlaceRow {
    pub id: String,
    pub name: String,
    /// "Unter den Linden 1, 10117 Berlin · 350 m".
    pub detail: String,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct SavedVm {
    pub rows: Vec<PlaceRow>,
}

#[derive(uniffi::Enum, Clone, Debug)]
pub enum SavedEvent {
    /// A row: show it on the map.
    Show(String),
}

#[derive(uniffi::Object, Default)]
pub struct Saved;

#[uniffi::export]
impl Saved {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self
    }

    pub fn view(&self) -> SavedVm {
        with(|st, places| {
            let mut list: Vec<(&Place, Option<f64>)> = places.iter().map(|p| (p, distance_from_me(st, p))).collect();
            // Nearest first once the position is known, else newest first.
            match st.me {
                Some(_) => list.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)),
                None => list.reverse(),
            }
            SavedVm {
                rows: list
                    .into_iter()
                    .map(|(p, d)| PlaceRow {
                        id: p.id.to_string(),
                        name: p.name.clone(),
                        detail: match d {
                            Some(d) => format!("{} · {}", p.address, distance_label(d)),
                            None => p.address.clone(),
                        },
                    })
                    .collect(),
            }
        })
    }

    pub async fn handle(&self, event: SavedEvent) -> SavedVm {
        match event {
            SavedEvent::Show(id) => {
                let place = with(|st, places| {
                    st.selected = id.parse().ok();
                    places.iter().find(|p| Some(p.id) == st.selected).cloned()
                });
                if let (Some(p), Some(m)) = (place, maps::maps()) {
                    let _ = m.move_to(MAP.into(), Region::around(p.coordinate(), 800.0), false).await;
                }
                show_on_map().await;
            }
        }
        self.view()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_read_naturally() {
        assert_eq!(distance_label(347.0), "350 m");
        assert_eq!(distance_label(4210.0), "4.2 km");
    }

    #[test]
    fn the_list_is_nearest_first_once_the_position_is_known() {
        *STATE.lock().unwrap() = State {
            places: Some(vec![
                Place { id: 1, name: "Far".into(), address: "A".into(), latitude: 52.60, longitude: 13.40 },
                Place { id: 2, name: "Near".into(), address: "B".into(), latitude: 52.52, longitude: 13.40 },
            ]),
            ..Default::default()
        };
        assert_eq!(Saved::new().view().rows[0].name, "Near"); // newest first without a position
        STATE.lock().unwrap().me = Some(Coordinate { latitude: 52.521, longitude: 13.40 });
        let rows = Saved::new().view().rows;
        assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Near", "Far"]);
        assert!(rows[0].detail.ends_with("110 m"), "{}", rows[0].detail);
    }
}
