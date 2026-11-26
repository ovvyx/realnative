import Foundation
import XCTest
@testable import RealNativeRuntime

/// Runs the shared touch-area table (runtime/conformance/hit-cases.json); the Kotlin runtime runs the same file.
final class HitAreaTests: XCTestCase {
    func testSharedCases() throws {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().appendingPathComponent("conformance/hit-cases.json")
        let cases = try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as! [[String: Any]]
        XCTAssertGreaterThan(cases.count, 10)
        for c in cases {
            let shape: RNHitShape = switch c["shape"] as! String {
            case "circle": .circle
            case "capsule": .capsule
            case "roundedRect": .roundedRect(CGFloat(c["radius"] as! Double))
            default: .rect
            }
            let got = RNTouch.contains(x: CGFloat(c["x"] as! Double), y: CGFloat(c["y"] as! Double),
                                       width: CGFloat(c["w"] as! Double), height: CGFloat(c["h"] as! Double),
                                       slop: CGFloat(c["slop"] as! Double), shape: shape)
            XCTAssertEqual(got, c["inside"] as! Bool, c["name"] as! String)
        }
    }
}
