import Foundation
import XCTest
@testable import RealNativeRuntime

/// Runs the shared case table (runtime/conformance/flex-cases.json); the Kotlin runtime runs the same file.
final class FlexConformanceTests: XCTestCase {
    func testSharedCases() throws {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().appendingPathComponent("conformance/flex-cases.json")
        let cases = try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as! [[String: Any]]
        XCTAssertGreaterThan(cases.count, 10)
        for c in cases {
            let st = c["style"] as! [String: Any]
            let style = FlexStyle(direction: FlexDirection(rawValue: st["direction"] as! String)!,
                                  gap: (st["gap"] as? Double) ?? 0,
                                  justify: FlexJustify(rawValue: (st["justify"] as? String) ?? "start")!,
                                  align: FlexAlign(rawValue: (st["align"] as? String) ?? "stretch")!,
                                  wrap: (st["wrap"] as? Bool) ?? false)
            let kids = (c["children"] as! [[String: Any]]).map { k -> FlexChild in
                FlexChild(grow: (k["grow"] as? Double) ?? 0, shrink: (k["shrink"] as? Double) ?? 0, fixedWidth: k["fixed"] as? Bool == true,
                          alignSelf: (k["alignSelf"] as? String).flatMap(FlexAlign.init(rawValue:)),
                          baseline: (k["baseline"] as? Double).map { b in { _, _ in b } }) { wp, hp in
                    if let n = k["text"] as? Double {
                        let ideal = n * (k["charW"] as! Double), lh = k["lineH"] as! Double
                        let w: Double = switch wp { case .ideal: ideal; case .atMost(let x): min(ideal, x); case .exactly(let x): x }
                        let lines = w > 0 ? (ideal / w).rounded(.up) : 1
                        if case .exactly(let h) = hp { return (w, h) }
                        return (w, lines * lh)
                    }
                    // A fixed-size view (`.width(..)` / `.height(..)`) keeps its size under any proposal.
                    if k["fixed"] as? Bool == true { return (k["w"] as! Double, k["h"] as! Double) }
                    let w: Double = { if case .exactly(let x) = wp { return x }; return k["w"] as! Double }()
                    let h: Double = { if case .exactly(let x) = hp { return x }; return k["h"] as! Double }()
                    return (w, h)
                }
            }
            func proposal(_ key: String) -> Proposal {
                if let v = c["exact" + key.prefix(1).uppercased() + key.dropFirst()] as? Double { return .exactly(v) }
                return (c[key] as? Double).map { .atMost($0) } ?? .ideal
            }
            let r = flexLayout(style, kids, width: proposal("width"), height: proposal("height"))
            let e = c["expect"] as! [String: Any]
            XCTAssertEqual([r.w, r.h], e["size"] as! [Double], "\(c["name"]!) size")
            XCTAssertEqual(r.frames.map { [$0.x, $0.y, $0.w, $0.h] }, e["frames"] as! [[Double]], "\(c["name"]!) frames")
        }
    }

    func testBundledFontsRegister() {
        RNFonts.register()
        XCTAssertNotNil(UIFont(name: "Inter-Regular", size: 15))
        XCTAssertNotNil(UIFont(name: "Inter-SemiBold", size: 15))
        XCTAssertNotNil(UIFont(name: "Inter-Bold", size: 15))
    }
}
