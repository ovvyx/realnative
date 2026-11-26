import Foundation
import XCTest
@testable import RealNativeRuntime

/// Runs the shared snapping table (runtime/conformance/snap-cases.json); the Kotlin runtime runs the same file.
final class SnapTests: XCTestCase {
    func testSharedCases() throws {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().appendingPathComponent("conformance/snap-cases.json")
        let cases = try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as! [[String: Any]]
        XCTAssertGreaterThan(cases.count, 10)
        for c in cases {
            let align: RNSnapAlignment = switch c["align"] as? String {
            case "center": .center
            case "end": .end
            default: .start
            }
            let offsets = c["offsets"] as? [Double]
            let start = c["snapToStart"] as? Bool ?? true, end = c["snapToEnd"] as? Bool ?? true
            let points = RNSnap.points(interval: c["interval"] as? Double, offsets: offsets, align: align,
                                       viewport: c["viewport"] as! Double, max: c["max"] as! Double,
                                       snapToStart: start, snapToEnd: end)
            let got = RNSnap.target(points: points, current: c["current"] as! Double, projected: c["projected"] as! Double,
                                    direction: c["direction"] as! Int, nextOnly: c["nextOnly"] as? Bool ?? false,
                                    freeBefore: start ? nil : offsets?.first, freeAfter: end ? nil : offsets?.last)
            XCTAssertEqual(got, c["expect"] as! Double, accuracy: 0.001, c["name"] as! String)
        }
        XCTAssertEqual(RNSnap.decelerationFactor(0.998), 1, accuracy: 1e-9)
        XCTAssertLessThan(RNSnap.decelerationFactor(0.99), 0.2)
    }
}
