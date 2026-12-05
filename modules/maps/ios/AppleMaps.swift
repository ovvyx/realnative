// Adapter: Maps contract → MapKit for SwiftUI. App logic's markers, circles and camera moves reach the
// `map_view` on screen through `MapsHub`; its taps and region changes go back as events. No logic:
// values in, events out.
import MapKit
import SwiftUI

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makeMaps() -> any Maps { AppleMapsAdapter() }

public final class AppleMapsAdapter: Maps, @unchecked Sendable {
    public init() {}

    public func nextEvent() async throws -> MapEvent { await MapsHub.shared.nextEvent() }

    public func setMarkers(map: String, markers: [Marker]) async throws {
        await MainActor.run { MapsHub.shared.state(map).markers = markers }
    }

    public func setCircles(map: String, circles: [Circle]) async throws {
        await MainActor.run { MapsHub.shared.state(map).circles = circles }
    }

    public func setPolylines(map: String, polylines: [Polyline]) async throws {
        await MainActor.run { MapsHub.shared.state(map).polylines = polylines }
    }

    public func setPolygons(map: String, polygons: [Polygon]) async throws {
        await MainActor.run { MapsHub.shared.state(map).polygons = polygons }
    }

    public func setOptions(map: String, options: MapOptions) async throws {
        await MainActor.run { MapsHub.shared.state(map).options = options }
    }

    public func moveTo(map: String, region: Region, animated: Bool) async throws {
        await MainActor.run {
            let s = MapsHub.shared.state(map)
            s.move = MapMove(region: region, animated: animated, serial: s.move.serial + 1)
        }
    }

    public func pointFor(map: String, coordinate: Coordinate) async throws -> ScreenPoint? {
        await MainActor.run { MapsHub.shared.projectors[map]?.point(for: coordinate) }
    }

    public func coordinateFor(map: String, point: ScreenPoint) async throws -> Coordinate? {
        await MainActor.run { MapsHub.shared.projectors[map]?.coordinate(for: point) }
    }

    public func snapshot(map: String) async throws -> String {
        guard let p = await MainActor.run(body: { MapsHub.shared.projectors[map] }) else {
            throw MapsError.Platform(detail: "map \(map) is not on screen")
        }
        guard let image = await p.snapshot(), let png = image.pngData() else { throw MapsError.Platform(detail: "no snapshot") }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("map-\(UUID().uuidString).png")
        do { try png.write(to: url) } catch { throw MapsError.Platform(detail: error.localizedDescription) }
        return url.path
    }

    public func moveCamera(map: String, camera: Camera, animated: Bool) async throws {
        await MainActor.run {
            let s = MapsHub.shared.state(map)
            s.move = MapMove(camera: camera, animated: animated, serial: s.move.serial + 1)
        }
    }
}

public struct MapMove: Equatable, Sendable {
    /// A region to show, or a camera (one of them).
    public var region: Region?
    public var camera: Camera?
    public var animated = false
    /// Grows with each move: a renderer moves when it changes.
    public var serial = 0

    public static func == (a: MapMove, b: MapMove) -> Bool { a.serial == b.serial }
}

/// What app logic set for one map.
@MainActor @Observable public final class MapState {
    public internal(set) var markers: [Marker] = []
    public internal(set) var circles: [Circle] = []
    public internal(set) var polylines: [Polyline] = []
    public internal(set) var polygons: [Polygon] = []
    /// `MapOptions::default()` of the contract until app logic sets options.
    public internal(set) var options = MapOptions(
        mapType: .standard, showsTraffic: false, showsBuildings: true, showsPointsOfInterest: true,
        showsCompass: true, showsScale: false, showsMyLocationButton: false, scrollEnabled: true,
        zoomEnabled: true, rotateEnabled: true, pitchEnabled: true, minZoom: nil, maxZoom: nil, bounds: nil,
        padding: EdgeInsets(top: 0, right: 0, bottom: 0, left: 0))
    /// The last move asked for (also where a map not shown yet starts).
    public internal(set) var move = MapMove()
}

/// A map on screen as app logic can query it: its projection and a picture of it.
@MainActor public protocol MapProjector: AnyObject {
    func point(for c: Coordinate) -> ScreenPoint?
    func coordinate(for p: ScreenPoint) -> Coordinate?
    func snapshot() async -> UIImage?
}

/// Map implementations other modules add (`maps_google`: Google Maps on iOS), by provider name.
@MainActor public enum MapRenderers {
    public static var google: ((_ id: String, _ showsUserLocation: Bool, _ image: @escaping @MainActor (String) -> UIImage?) -> AnyView)?
}

/// The state of every map (by id), and the events of all maps.
public final class MapsHub: @unchecked Sendable {
    public static let shared = MapsHub()
    @MainActor private var maps: [String: MapState] = [:]
    /// The maps on screen, by id (registered by the map views).
    @MainActor public var projectors: [String: any MapProjector] = [:]
    private let lock = NSLock()
    private var waiting: [CheckedContinuation<MapEvent, Never>] = []
    private var queued: [MapEvent] = []

    @MainActor public func state(_ id: String) -> MapState {
        if let s = maps[id] { return s }
        let s = MapState()
        maps[id] = s
        return s
    }

    public func send(_ e: MapEvent) {
        let cont: CheckedContinuation<MapEvent, Never>? = lock.withLock {
            if waiting.isEmpty {
                queued.append(e)
                return nil
            }
            return waiting.removeFirst()
        }
        cont?.resume(returning: e)
    }

    func nextEvent() async -> MapEvent {
        await withCheckedContinuation { cont in
            lock.withLock {
                if queued.isEmpty {
                    waiting.append(cont)
                } else {
                    cont.resume(returning: queued.removeFirst())
                }
            }
        }
    }
}

/// The `map_view(id, provider, shows_user_location)` on iOS: Google Maps when `provider` is
/// "google" and the `maps_google` module is in the app, else an Apple map (light or dark with the app).
public struct RNMap: View {
    let id: String
    let provider: String
    let showsUserLocation: Bool
    let image: @MainActor (String) -> UIImage?

    /// `image`: the app's picture of a name (`assets/images/<name>.png`), for marker images.
    public init(id: String, provider: String, showsUserLocation: Bool, image: @escaping @MainActor (String) -> UIImage? = { _ in nil }) {
        self.id = id
        self.provider = provider
        self.showsUserLocation = showsUserLocation
        self.image = image
    }

    public var body: some View {
        if provider == "google", let google = MapRenderers.google {
            google(id, showsUserLocation, image)
        } else {
            AppleMap(id: id, showsUserLocation: showsUserLocation, image: image)
        }
    }
}

struct AppleMap: View {
    let id: String
    let showsUserLocation: Bool
    let image: @MainActor (String) -> UIImage?
    @State private var position: MapCameraPosition = .automatic
    /// The marker the user tapped (MapKit selects it).
    @State private var selection: String?
    /// When a marker was last selected: the same tap must not also count as a tap on the map.
    @State private var selectedAt = Date.distantPast
    /// A marker being dragged and how far.
    @State private var dragging: (id: String, offset: CGSize)?
    @State private var projector = AppleProjector()

    var body: some View {
        let s = MapsHub.shared.state(id)
        let o = s.options
        MapReader { proxy in
            Map(position: $position, bounds: Self.bounds(o), interactionModes: Self.modes(o), selection: $selection) {
                if showsUserLocation {
                    UserAnnotation()
                }
                ForEach(s.polygons, id: \.id) { g in
                    MapPolygon(coordinates: g.points.map(\.cl))
                        .foregroundStyle(Color(argb: g.fillColor))
                        .stroke(Color(argb: g.strokeColor), lineWidth: g.strokeWidth)
                }
                ForEach(s.polylines, id: \.id) { l in
                    MapPolyline(coordinates: l.points.map(\.cl), contourStyle: l.geodesic ? .geodesic : .straight)
                        .stroke(Color(argb: l.color), lineWidth: l.width)
                }
                ForEach(s.circles, id: \.id) { c in
                    MapCircle(center: c.center.cl, radius: c.radiusMeters)
                        .foregroundStyle(Color(argb: c.fillColor))
                        .stroke(Color(argb: c.strokeColor), lineWidth: c.strokeWidth)
                }
                ForEach(s.markers, id: \.id) { m in
                    if m.image != nil || m.draggable || m.rotation != 0 || m.opacity < 1 {
                        Annotation(m.title, coordinate: m.coordinate.cl, anchor: UnitPoint(x: m.anchorX, y: m.anchorY)) {
                            markerView(m, proxy)
                        }
                        .tag(m.id)
                    } else {
                        MapKit.Marker(m.title, coordinate: m.coordinate.cl)
                            .tint(m.color.map { Color(rgb: $0) } ?? .red)
                            .tag(m.id)
                    }
                }
            }
            .mapStyle(Self.style(o))
            .mapControls {
                if showsUserLocation && o.showsMyLocationButton { MapUserLocationButton() }
                if o.showsCompass { MapCompass() }
                if o.showsScale { MapScaleView() }
                if o.pitchEnabled { MapPitchToggle() }
            }
            .onAppear {
                projector.proxy = proxy
                MapsHub.shared.projectors[id] = projector
            }
            .onDisappear { if MapsHub.shared.projectors[id] === projector { MapsHub.shared.projectors[id] = nil } }
            .onGeometryChange(for: CGSize.self) { $0.size } action: { projector.size = $0 }
            .safeAreaPadding(SwiftUI.EdgeInsets(top: o.padding.top, leading: o.padding.left, bottom: o.padding.bottom, trailing: o.padding.right))
            .onMapCameraChange(frequency: .onEnd) { ctx in
                let c = ctx.camera
                projector.region = ctx.region
                projector.options = o
                MapsHub.shared.send(.regionChanged(map: id, region: Region(ctx.region), camera: Camera(
                    center: Coordinate(c.centerCoordinate), zoom: Self.zoom(c.distance), heading: c.heading, pitch: c.pitch)))
            }
            .onTapGesture { point in
                guard let c = proxy.convert(point, from: .local) else { return }
                // A tap on a marker selects it first: not also a tap on the map.
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) {
                    if Date().timeIntervalSince(selectedAt) > 0.3 {
                        MapsHub.shared.send(.tapped(map: id, coordinate: Coordinate(c)))
                    }
                }
            }
            .onChange(of: selection) { _, picked in
                guard let picked else { return }
                selectedAt = Date()
                MapsHub.shared.send(.markerTapped(map: id, id: picked))
            }
            .gesture(
                LongPressGesture(minimumDuration: 0.5)
                    .sequenced(before: DragGesture(minimumDistance: 0, coordinateSpace: .local))
                    .onEnded { value in
                        if case .second(true, let drag?) = value, let c = proxy.convert(drag.location, from: .local) {
                            MapsHub.shared.send(.longPressed(map: id, coordinate: Coordinate(c)))
                        }
                    }
            )
        }
        .onAppear { if let p = Self.position(s.move) { position = p } }
        .onChange(of: s.move) { _, m in
            guard let p = Self.position(m) else { return }
            if m.animated {
                withAnimation(.easeInOut(duration: 0.35)) { position = p }
            } else {
                position = p
            }
        }
    }
}

/// The Apple map's projection (MapKit's MapProxy) and pictures (MKMapSnapshotter: the map without
/// the app's overlays, as SwiftUI maps cannot be rendered to an image).
@MainActor final class AppleProjector: MapProjector {
    var proxy: MapProxy?
    var size = CGSize(width: 300, height: 300)
    var region: MKCoordinateRegion?
    var options: MapOptions?

    func point(for c: Coordinate) -> ScreenPoint? {
        proxy?.convert(c.cl, to: .local).map { ScreenPoint(x: $0.x, y: $0.y) }
    }

    func coordinate(for p: ScreenPoint) -> Coordinate? {
        proxy?.convert(CGPoint(x: p.x, y: p.y), from: .local).map { Coordinate($0) }
    }

    func snapshot() async -> UIImage? {
        guard let region else { return nil }
        let o = MKMapSnapshotter.Options()
        o.region = region
        o.size = size
        o.mapType = switch options?.mapType {
        case .satellite: .satellite
        case .hybrid: .hybrid
        default: .standard
        }
        return try? await MKMapSnapshotter(options: o).start().image
    }
}

extension AppleMap {
    /// A marker drawn by the app: its image (or a pin), rotated and faded; draggable after a long press.
    @ViewBuilder func markerView(_ m: Marker, _ proxy: MapProxy) -> some View {
        let offset = dragging?.id == m.id ? dragging!.offset : .zero
        let face = Group {
            if let name = m.image, let img = image(name) {
                Image(uiImage: img)
            } else {
                Image(systemName: "mappin.circle.fill")
                    .font(.title)
                    .foregroundStyle(m.color.map { Color(rgb: $0) } ?? .red)
            }
        }
        .rotationEffect(.degrees(m.rotation))
        .opacity(m.opacity)
        .zIndex(m.zIndex)
        .offset(offset)
        if m.draggable {
            face.gesture(
                LongPressGesture(minimumDuration: 0.3)
                    .sequenced(before: DragGesture())
                    .onChanged { v in
                        if case .second(true, let d?) = v { dragging = (m.id, d.translation) }
                    }
                    .onEnded { v in
                        defer { dragging = nil }
                        guard case .second(true, let d?) = v,
                              let start = proxy.convert(m.coordinate.cl, to: .local),
                              let c = proxy.convert(CGPoint(x: start.x + d.translation.width, y: start.y + d.translation.height), from: .local)
                        else { return }
                        MapsHub.shared.send(.markerDragged(map: id, id: m.id, coordinate: Coordinate(c)))
                    }
            )
        } else {
            face
        }
    }

    static func style(_ o: MapOptions) -> MapStyle {
        let poi: PointOfInterestCategories = o.showsPointsOfInterest ? .all : .excludingAll
        let elevation: MapStyle.Elevation = o.showsBuildings || o.mapType == .terrain ? .realistic : .flat
        switch o.mapType {
        case .satellite: return .imagery(elevation: elevation)
        case .hybrid: return .hybrid(elevation: elevation, pointsOfInterest: poi, showsTraffic: o.showsTraffic)
        case .standard, .terrain: return .standard(elevation: elevation, pointsOfInterest: poi, showsTraffic: o.showsTraffic)
        }
    }

    static func modes(_ o: MapOptions) -> MapInteractionModes {
        var m: MapInteractionModes = []
        if o.scrollEnabled { m.insert(.pan) }
        if o.zoomEnabled { m.insert(.zoom) }
        if o.rotateEnabled { m.insert(.rotate) }
        if o.pitchEnabled { m.insert(.pitch) }
        return m
    }

    /// A Google zoom level as a MapKit camera distance (zoom z shows about 40 000 km / 2^z across).
    static func distance(_ zoom: Double) -> Double { 40_075_000 / pow(2, zoom) }
    static func zoom(_ distance: Double) -> Double { log2(40_075_000 / max(distance, 1)) }

    static func position(_ m: MapMove) -> MapCameraPosition? {
        if let c = m.camera {
            return .camera(MapCamera(centerCoordinate: c.center.cl, distance: distance(c.zoom), heading: c.heading, pitch: c.pitch))
        }
        return m.region.map { .region($0.mk) }
    }

    /// The area the center stays in and the zoom limits.
    static func bounds(_ o: MapOptions) -> MapCameraBounds? {
        guard o.minZoom != nil || o.maxZoom != nil || o.bounds != nil else { return nil }
        let minD = o.maxZoom.map(distance), maxD = o.minZoom.map(distance)
        if let b = o.bounds {
            return MapCameraBounds(centerCoordinateBounds: b.mk, minimumDistance: minD, maximumDistance: maxD)
        }
        return MapCameraBounds(minimumDistance: minD, maximumDistance: maxD)
    }
}

extension Coordinate {
    var cl: CLLocationCoordinate2D { CLLocationCoordinate2D(latitude: latitude, longitude: longitude) }
    init(_ c: CLLocationCoordinate2D) { self.init(latitude: c.latitude, longitude: c.longitude) }
}

extension Region {
    var mk: MKCoordinateRegion {
        MKCoordinateRegion(center: center.cl, span: MKCoordinateSpan(latitudeDelta: latitudeDelta, longitudeDelta: longitudeDelta))
    }
    init(_ r: MKCoordinateRegion) {
        self.init(center: Coordinate(r.center), latitudeDelta: r.span.latitudeDelta, longitudeDelta: r.span.longitudeDelta)
    }
}

extension Color {
    init(rgb: UInt32) {
        self.init(red: Double((rgb >> 16) & 0xFF) / 255, green: Double((rgb >> 8) & 0xFF) / 255, blue: Double(rgb & 0xFF) / 255)
    }
    init(argb: UInt32) {
        self.init(.sRGB, red: Double((argb >> 16) & 0xFF) / 255, green: Double((argb >> 8) & 0xFF) / 255,
                  blue: Double(argb & 0xFF) / 255, opacity: Double((argb >> 24) & 0xFF) / 255)
    }
}
