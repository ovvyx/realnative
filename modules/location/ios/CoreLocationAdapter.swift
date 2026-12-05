// Adapter: Location contract → Core Location (CLLocationManager) and CLGeocoder. No logic: the
// permission, positions and addresses as the system gives them.
import CoreLocation
import Foundation

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makeLocation() -> any Location { CoreLocationAdapter() }

public final class CoreLocationAdapter: NSObject, Location, CLLocationManagerDelegate, @unchecked Sendable {
    private let manager = CLLocationManager()
    private let lock = NSLock()
    private var permissionWaiters: [CheckedContinuation<LocationPermission, Never>] = []
    private var fixWaiters: [CheckedContinuation<CLLocation?, Never>] = []
    private var updateWaiters: [CheckedContinuation<Position?, Never>] = []
    private var queuedUpdates: [Position] = []
    private var updating = false

    override public init() {
        super.init()
        manager.delegate = self
    }

    public func permission() async throws -> LocationPermission { Self.permission(manager.authorizationStatus) }

    public func requestPermission() async throws -> LocationPermission {
        guard manager.authorizationStatus == .notDetermined else { return Self.permission(manager.authorizationStatus) }
        return await withCheckedContinuation { cont in
            lock.withLock { permissionWaiters.append(cont) }
            DispatchQueue.main.async { self.manager.requestWhenInUseAuthorization() }
        }
    }

    public func servicesEnabled() async throws -> Bool {
        await Task.detached { CLLocationManager.locationServicesEnabled() }.value
    }

    public func currentPosition(accuracy: Accuracy, timeoutMs: UInt32) async throws -> Position {
        try await checkAllowed()
        manager.desiredAccuracy = Self.accuracy(accuracy)
        let fix: CLLocation? = await withCheckedContinuation { cont in
            lock.withLock { fixWaiters.append(cont) }
            DispatchQueue.main.async { self.manager.requestLocation() }
            DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(Int(timeoutMs))) { self.finishFix(nil) }
        }
        guard let fix else { throw LocationError.Unavailable }
        return Self.position(fix)
    }

    public func lastKnownPosition(maxAgeMs: UInt32) async throws -> Position? {
        guard let l = manager.location, -l.timestamp.timeIntervalSinceNow * 1000 <= Double(maxAgeMs) else { return nil }
        return Self.position(l)
    }

    public func startUpdates(accuracy: Accuracy, distanceMeters: Double) async throws {
        try await checkAllowed()
        manager.desiredAccuracy = Self.accuracy(accuracy)
        manager.distanceFilter = distanceMeters > 0 ? distanceMeters : kCLDistanceFilterNone
        lock.withLock { updating = true }
        await MainActor.run { manager.startUpdatingLocation() }
    }

    public func nextUpdate() async throws -> Position {
        let p: Position? = await withCheckedContinuation { cont in
            lock.withLock {
                if !queuedUpdates.isEmpty {
                    cont.resume(returning: queuedUpdates.removeFirst())
                } else if !updating {
                    cont.resume(returning: nil)
                } else {
                    updateWaiters.append(cont)
                }
            }
        }
        guard let p else { throw LocationError.Unavailable }
        return p
    }

    public func stopUpdates() async throws {
        await MainActor.run { manager.stopUpdatingLocation() }
        let waiters = lock.withLock {
            updating = false
            queuedUpdates.removeAll()
            defer { updateWaiters.removeAll() }
            return updateWaiters
        }
        waiters.forEach { $0.resume(returning: nil) }
    }

    public func reverseGeocode(coordinate: Coordinate) async throws -> [Address] {
        do {
            let marks = try await CLGeocoder().reverseGeocodeLocation(CLLocation(latitude: coordinate.latitude, longitude: coordinate.longitude))
            return marks.map(Self.address)
        } catch let e as CLError where e.code == .geocodeFoundNoResult {
            return []
        } catch {
            throw LocationError.Platform(detail: error.localizedDescription)
        }
    }

    public func geocode(query: String) async throws -> [Address] {
        do {
            return try await CLGeocoder().geocodeAddressString(query).map(Self.address)
        } catch let e as CLError where e.code == .geocodeFoundNoResult {
            return []
        } catch {
            throw LocationError.Platform(detail: error.localizedDescription)
        }
    }

    // MARK: delegate

    public func locationManagerDidChangeAuthorization(_ m: CLLocationManager) {
        let status = m.authorizationStatus
        guard status != .notDetermined else { return }
        let waiters = lock.withLock { defer { permissionWaiters.removeAll() }; return permissionWaiters }
        waiters.forEach { $0.resume(returning: Self.permission(status)) }
    }

    public func locationManager(_ m: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
        guard let last = locations.last else { return }
        finishFix(last)
        let p = Self.position(last)
        let waiter: CheckedContinuation<Position?, Never>? = lock.withLock {
            guard updating else { return nil }
            if updateWaiters.isEmpty {
                queuedUpdates.append(p)
                if queuedUpdates.count > 20 { queuedUpdates.removeFirst() }
                return nil
            }
            return updateWaiters.removeFirst()
        }
        waiter?.resume(returning: p)
    }

    public func locationManager(_ m: CLLocationManager, didFailWithError error: Error) {
        // `locationUnknown` is temporary: the system keeps trying until the timeout.
        if (error as? CLError)?.code != .locationUnknown { finishFix(nil) }
    }

    private func finishFix(_ l: CLLocation?) {
        let waiters = lock.withLock { defer { fixWaiters.removeAll() }; return fixWaiters }
        waiters.forEach { $0.resume(returning: l) }
    }

    private func checkAllowed() async throws {
        switch manager.authorizationStatus {
        case .authorizedAlways, .authorizedWhenInUse: break
        default: throw LocationError.NotAllowed
        }
        if !(try await servicesEnabled()) { throw LocationError.ServicesOff }
    }

    // MARK: conversions

    static func permission(_ s: CLAuthorizationStatus) -> LocationPermission {
        switch s {
        case .notDetermined: .notDetermined
        case .authorizedAlways: .always
        case .authorizedWhenInUse: .whileInUse
        default: .denied
        }
    }

    static func accuracy(_ a: Accuracy) -> CLLocationAccuracy {
        switch a {
        case .high: kCLLocationAccuracyBest
        case .balanced: kCLLocationAccuracyHundredMeters
        case .low: kCLLocationAccuracyKilometer
        }
    }

    static func position(_ l: CLLocation) -> Position {
        Position(
            coordinate: Coordinate(latitude: l.coordinate.latitude, longitude: l.coordinate.longitude),
            accuracyMeters: l.horizontalAccuracy,
            altitudeMeters: l.verticalAccuracy >= 0 ? l.altitude : nil,
            speed: l.speed >= 0 ? l.speed : nil,
            course: l.course >= 0 ? l.course : nil,
            timestampMs: Int64(l.timestamp.timeIntervalSince1970 * 1000)
        )
    }

    static func address(_ p: CLPlacemark) -> Address {
        Address(
            name: p.name ?? "",
            street: p.thoroughfare ?? "",
            houseNumber: p.subThoroughfare ?? "",
            postalCode: p.postalCode ?? "",
            city: p.locality ?? "",
            region: p.administrativeArea ?? "",
            country: p.country ?? "",
            countryCode: p.isoCountryCode ?? "",
            coordinate: Coordinate(latitude: p.location?.coordinate.latitude ?? 0, longitude: p.location?.coordinate.longitude ?? 0)
        )
    }
}
