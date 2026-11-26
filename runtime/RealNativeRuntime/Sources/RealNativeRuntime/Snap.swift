// Snap points and the resting offset of a scroll view: `snap_to_interval` / `snap_to_offsets` /
// `snap_to_alignment` / `snap_to_start` / `snap_to_end` / `disable_interval_momentum` and paging.
// Pure; mirrors Snap.kt (runtime/android). Shared cases: runtime/conformance/snap-cases.json.
import Foundation

public enum RNSnapAlignment: Sendable { case start, center, end }

public enum RNSnap {
    /// Snap points (offsets along the scroll axis) within 0…max, sorted.
    /// Interval points are placed so that items of that size line up with the viewport's start,
    /// centre or end; 0 and `max` are always reachable. Offsets add 0 / `max` unless `snapToStart` /
    /// `snapToEnd` is false.
    public static func points(interval: Double?, offsets: [Double]?, align: RNSnapAlignment, viewport: Double,
                              max maxOffset: Double, snapToStart: Bool = true, snapToEnd: Bool = true) -> [Double] {
        var p: [Double] = []
        if let i = interval, i > 0 {
            let shift: Double = switch align {
            case .start: 0
            case .center: -(viewport - i) / 2
            case .end: -(viewport - i)
            }
            var k = (-shift / i).rounded(.up)
            while shift + k * i <= maxOffset {
                p.append(shift + k * i)
                k += 1
            }
            p += [0, maxOffset]
        } else if let o = offsets {
            p = o.map { min(max(0, $0), maxOffset) }
            if snapToStart { p.append(0) }
            if snapToEnd { p.append(maxOffset) }
        }
        return Array(Set(p)).sorted()
    }

    /// Where the scroll view comes to rest.
    /// - `projected`: where it would stop without snapping; `current`: where the finger lifted;
    ///   `direction`: the fling direction (-1, 0 for a slow release, 1).
    /// - `nextOnly` (`disable_interval_momentum`, paging): the next point in the fling's direction, or the
    ///   nearest one after a slow release. Otherwise the point nearest to `projected`.
    /// - Offsets with `snapToStart` / `snapToEnd` false scroll freely before the first / after the last.
    public static func target(points: [Double], current: Double, projected: Double, direction: Int,
                              nextOnly: Bool, freeBefore: Double? = nil, freeAfter: Double? = nil) -> Double {
        guard let first = points.first, let last = points.last else { return projected }
        if let b = freeBefore, projected < b { return projected }
        if let a = freeAfter, projected > a { return projected }
        let eps = 0.5
        if nextOnly && direction > 0 { return points.first { $0 > current + eps } ?? last }
        if nextOnly && direction < 0 { return points.last { $0 < current - eps } ?? first }
        let to = nextOnly ? current : projected
        return points.min { abs($0 - to) < abs($1 - to) } ?? to
    }

    /// Scale of a fling's travel for a deceleration rate: UIScrollView travels v·r/(1−r) (r per ms),
    /// relative to the default rate 0.998.
    public static func decelerationFactor(_ rate: Double) -> Double {
        (rate / (1 - rate)) / (0.998 / (1 - 0.998))
    }
}
