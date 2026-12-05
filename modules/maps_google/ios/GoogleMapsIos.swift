// Adapter: makes Google Maps (GMSMapView) the `map_view` of the `maps` module for provider "google".
// The same state (MapsHub: markers, circles, camera) and events as the Apple map. No logic.
import GoogleMaps
import MapsUI
import SwiftUI

/// Factory used by the generated root view (UI-scoped contract, ADR-0004): gives the SDK its key and
/// registers the Google map with the `maps` module.
@MainActor public func makeGoogleMapsIos() -> any GoogleMapsIos {
    let key = (Bundle.main.object(forInfoDictionaryKey: "GoogleMapsAPIKey") as? String) ?? ""
    // An unset build setting stays "$(GOOGLE_MAPS_IOS_API_KEY)" or turns empty.
    let ok = !key.isEmpty && !key.hasPrefix("$(")
    if ok {
        GMSServices.provideAPIKey(key)
        MapRenderers.google = { id, me, image in AnyView(RNGoogleMap(id: id, showsUserLocation: me, image: image)) }
    }
    return GoogleMapsIosAdapter(available: ok)
}

final class GoogleMapsIosAdapter: GoogleMapsIos, @unchecked Sendable {
    let isAvailable: Bool
    init(available: Bool) { isAvailable = available }
    func available() async throws -> Bool { isAvailable }
}

/// The Google map for one `map_view`: reads the map's state from MapsHub, reports its events there.
struct RNGoogleMap: UIViewRepresentable {
    let id: String
    let showsUserLocation: Bool
    let image: @MainActor (String) -> UIImage?
    @Environment(\.colorScheme) private var scheme

    func makeCoordinator() -> Coordinator { Coordinator(id: id) }

    func makeUIView(context: Context) -> GMSMapView {
        let options = GMSMapViewOptions()
        if let c = Self.camera(MapsHub.shared.state(id).move) { options.camera = c }
        let map = GMSMapView(options: options)
        map.delegate = context.coordinator
        context.coordinator.lastMove = MapsHub.shared.state(id).move.serial
        context.coordinator.projector.map = map
        MapsHub.shared.projectors[id] = context.coordinator.projector
        return map
    }

    func updateUIView(_ map: GMSMapView, context: Context) {
        // Reading the state here makes SwiftUI call this again when app logic changes it.
        let s = MapsHub.shared.state(id)
        map.isMyLocationEnabled = showsUserLocation
        map.overrideUserInterfaceStyle = scheme == .dark ? .dark : .light
        context.coordinator.apply(map, s.options, showsUserLocation: showsUserLocation)
        context.coordinator.image = image
        context.coordinator.sync(map, markers: s.markers, circles: s.circles)
        context.coordinator.sync(map, polylines: s.polylines, polygons: s.polygons)
        if s.move.serial != context.coordinator.lastMove, let c = Self.camera(s.move) {
            context.coordinator.lastMove = s.move.serial
            let update = GMSCameraUpdate.setCamera(c)
            if s.move.animated { map.animate(with: update) } else { map.moveCamera(update) }
        }
    }

    /// A move as a camera: the camera asked for, or a region's center zoomed so its height fits (as on
    /// Android).
    static func camera(_ m: MapMove) -> GMSCameraPosition? {
        if let c = m.camera {
            return GMSCameraPosition(latitude: c.center.latitude, longitude: c.center.longitude, zoom: Float(c.zoom),
                                     bearing: c.heading, viewingAngle: min(max(c.pitch, 0), 90))
        }
        guard let r = m.region else { return nil }
        let zoom = Float(log2(180.0 / max(r.latitudeDelta, 1e-6))).clamped(2, 20)
        return GMSCameraPosition(latitude: r.center.latitude, longitude: r.center.longitude, zoom: zoom)
    }

    static func dismantleUIView(_ map: GMSMapView, coordinator: Coordinator) {
        if MapsHub.shared.projectors[coordinator.id] === coordinator.projector { MapsHub.shared.projectors[coordinator.id] = nil }
    }

    @MainActor final class Coordinator: NSObject, GMSMapViewDelegate {
        let projector = GoogleProjector()
        let id: String
        var lastMove = 0
        var image: @MainActor (String) -> UIImage? = { _ in nil }
        private var markers: [String: GMSMarker] = [:]
        private var circles: [String: GMSCircle] = [:]
        private var lines: [String: GMSPolyline] = [:]
        private var areas: [String: GMSPolygon] = [:]
        private var poiHidden = false

        func apply(_ map: GMSMapView, _ o: MapOptions, showsUserLocation: Bool) {
            map.mapType = switch o.mapType {
            case .standard: .normal
            case .satellite: .satellite
            case .hybrid: .hybrid
            case .terrain: .terrain
            }
            map.isTrafficEnabled = o.showsTraffic
            map.isBuildingsEnabled = o.showsBuildings
            if poiHidden == o.showsPointsOfInterest {
                poiHidden = !o.showsPointsOfInterest
                map.mapStyle = poiHidden ? try? GMSMapStyle(jsonString: Self.noPoi) : nil
            }
            map.settings.compassButton = o.showsCompass
            map.settings.myLocationButton = showsUserLocation && o.showsMyLocationButton
            map.settings.scrollGestures = o.scrollEnabled
            map.settings.zoomGestures = o.zoomEnabled
            map.settings.rotateGestures = o.rotateEnabled
            map.settings.tiltGestures = o.pitchEnabled
            map.setMinZoom(Float(o.minZoom ?? Double(kGMSMinZoomLevel)), maxZoom: Float(o.maxZoom ?? Double(kGMSMaxZoomLevel)))
            map.padding = UIEdgeInsets(top: o.padding.top, left: o.padding.left, bottom: o.padding.bottom, right: o.padding.right)
            map.cameraTargetBounds = o.bounds.map { b in
                GMSCoordinateBounds(
                    coordinate: CLLocationCoordinate2D(latitude: b.center.latitude - b.latitudeDelta / 2, longitude: b.center.longitude - b.longitudeDelta / 2),
                    coordinate: CLLocationCoordinate2D(latitude: b.center.latitude + b.latitudeDelta / 2, longitude: b.center.longitude + b.longitudeDelta / 2))
            }
        }

        static let noPoi = #"[{"featureType":"poi","stylers":[{"visibility":"off"}]},{"featureType":"transit","elementType":"labels.icon","stylers":[{"visibility":"off"}]}]"#

        func sync(_ map: GMSMapView, polylines: [Polyline], polygons: [Polygon]) {
            let lids = Set(polylines.map(\.id))
            for (k, l) in lines where !lids.contains(k) {
                l.map = nil
                lines[k] = nil
            }
            for w in polylines {
                let l = lines[w.id] ?? GMSPolyline()
                l.path = Self.path(w.points)
                l.strokeColor = UIColor(argb: w.color)
                l.strokeWidth = w.width
                l.geodesic = w.geodesic
                if l.map == nil { l.map = map }
                lines[w.id] = l
            }
            let gids = Set(polygons.map(\.id))
            for (k, g) in areas where !gids.contains(k) {
                g.map = nil
                areas[k] = nil
            }
            for w in polygons {
                let g = areas[w.id] ?? GMSPolygon()
                g.path = Self.path(w.points)
                g.strokeColor = UIColor(argb: w.strokeColor)
                g.strokeWidth = w.strokeWidth
                g.fillColor = UIColor(argb: w.fillColor)
                if g.map == nil { g.map = map }
                areas[w.id] = g
            }
        }

        static func path(_ points: [Coordinate]) -> GMSPath {
            let p = GMSMutablePath()
            for c in points { p.add(CLLocationCoordinate2D(latitude: c.latitude, longitude: c.longitude)) }
            return p
        }

        init(id: String) { self.id = id }

        @MainActor func sync(_ map: GMSMapView, markers wanted: [Marker], circles wantedCircles: [MapsUI.Circle]) {
            let ids = Set(wanted.map(\.id))
            for (k, m) in markers where !ids.contains(k) {
                m.map = nil
                markers[k] = nil
            }
            for w in wanted {
                let m = markers[w.id] ?? GMSMarker()
                m.position = CLLocationCoordinate2D(latitude: w.coordinate.latitude, longitude: w.coordinate.longitude)
                m.title = w.title.isEmpty ? nil : w.title
                m.snippet = w.subtitle.isEmpty ? nil : w.subtitle
                if let name = w.image, let img = image(name) {
                    m.icon = img
                } else {
                    m.icon = w.color.map { GMSMarker.markerImage(with: UIColor(rgb: $0)) }
                }
                m.groundAnchor = CGPoint(x: w.anchorX, y: w.anchorY)
                m.isDraggable = w.draggable
                m.rotation = w.rotation
                m.opacity = Float(w.opacity)
                m.zIndex = Int32(w.zIndex)
                m.userData = w.id
                if m.map == nil { m.map = map }
                markers[w.id] = m
            }
            let cids = Set(wantedCircles.map(\.id))
            for (k, c) in circles where !cids.contains(k) {
                c.map = nil
                circles[k] = nil
            }
            for w in wantedCircles {
                let c = circles[w.id] ?? GMSCircle()
                c.position = CLLocationCoordinate2D(latitude: w.center.latitude, longitude: w.center.longitude)
                c.radius = w.radiusMeters
                c.strokeColor = UIColor(argb: w.strokeColor)
                c.strokeWidth = w.strokeWidth
                c.fillColor = UIColor(argb: w.fillColor)
                if c.map == nil { c.map = map }
                circles[w.id] = c
            }
        }

        func mapView(_ mapView: GMSMapView, didTapAt c: CLLocationCoordinate2D) {
            MapsHub.shared.send(.tapped(map: id, coordinate: Coordinate(latitude: c.latitude, longitude: c.longitude)))
        }

        func mapView(_ mapView: GMSMapView, didLongPressAt c: CLLocationCoordinate2D) {
            MapsHub.shared.send(.longPressed(map: id, coordinate: Coordinate(latitude: c.latitude, longitude: c.longitude)))
        }

        func mapView(_ mapView: GMSMapView, didTap marker: GMSMarker) -> Bool {
            if let k = marker.userData as? String { MapsHub.shared.send(.markerTapped(map: id, id: k)) }
            return false // the default: the info window opens and the camera centers it
        }

        func mapView(_ mapView: GMSMapView, didEndDragging marker: GMSMarker) {
            guard let k = marker.userData as? String else { return }
            let c = marker.position
            MapsHub.shared.send(.markerDragged(map: id, id: k, coordinate: Coordinate(latitude: c.latitude, longitude: c.longitude)))
        }

        func mapView(_ mapView: GMSMapView, idleAt position: GMSCameraPosition) {
            let b = GMSCoordinateBounds(region: mapView.projection.visibleRegion())
            MapsHub.shared.send(.regionChanged(map: id, region: Region(
                center: Coordinate(latitude: (b.northEast.latitude + b.southWest.latitude) / 2,
                                   longitude: (b.northEast.longitude + b.southWest.longitude) / 2),
                latitudeDelta: b.northEast.latitude - b.southWest.latitude,
                longitudeDelta: b.northEast.longitude - b.southWest.longitude),
                camera: Camera(center: Coordinate(latitude: position.target.latitude, longitude: position.target.longitude),
                               zoom: Double(position.zoom), heading: position.bearing, pitch: position.viewingAngle)))
        }
    }
}

extension Float {
    func clamped(_ lo: Float, _ hi: Float) -> Float { Swift.min(Swift.max(self, lo), hi) }
}

extension UIColor {
    convenience init(rgb: UInt32) {
        self.init(red: CGFloat((rgb >> 16) & 0xFF) / 255, green: CGFloat((rgb >> 8) & 0xFF) / 255, blue: CGFloat(rgb & 0xFF) / 255, alpha: 1)
    }
    convenience init(argb: UInt32) {
        self.init(red: CGFloat((argb >> 16) & 0xFF) / 255, green: CGFloat((argb >> 8) & 0xFF) / 255,
                  blue: CGFloat(argb & 0xFF) / 255, alpha: CGFloat((argb >> 24) & 0xFF) / 255)
    }
}

/// The Google map's projection and a picture of the view (markers and shapes included).
@MainActor final class GoogleProjector: MapProjector {
    weak var map: GMSMapView?

    func point(for c: Coordinate) -> ScreenPoint? {
        guard let map else { return nil }
        let p = map.projection.point(for: CLLocationCoordinate2D(latitude: c.latitude, longitude: c.longitude))
        return ScreenPoint(x: p.x, y: p.y)
    }

    func coordinate(for p: ScreenPoint) -> Coordinate? {
        guard let map else { return nil }
        let c = map.projection.coordinate(for: CGPoint(x: p.x, y: p.y))
        return Coordinate(latitude: c.latitude, longitude: c.longitude)
    }

    func snapshot() async -> UIImage? {
        guard let map else { return nil }
        return UIGraphicsImageRenderer(bounds: map.bounds).image { _ in
            map.drawHierarchy(in: map.bounds, afterScreenUpdates: true)
        }
    }
}
