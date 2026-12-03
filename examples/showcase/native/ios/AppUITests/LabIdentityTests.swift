import XCTest

/// The layout lab (`layout_lab` screen): every `box:` container's frame (points), written to
/// `$RN_FRAMES_OUT` (pass it as `TEST_RUNNER_RN_FRAMES_OUT`). The Android twin logs the same in dp
/// (`LabIdentityTest`); `realnative identity` compares them, sizes included.
final class LabIdentityTests: XCTestCase {
    static let marks = ["A1", "Mark", "Caption", "Pic end", "Wide end", "End", "Lead title", "Right", "Bottom", "Tight"]

    @MainActor
    func testDumpLabFrames() throws {
        let app = XCUIApplication()
        app.launchArguments = ["-rn-width", "360", "-rn-screen", "layout_lab"]
        app.launch()
        XCTAssertTrue(app.staticTexts["A1"].waitForExistence(timeout: 10))
        let root = try app.snapshot()
        let all = LayoutIdentityTests.all(root)
        // Measured from the first box (navigation bars are native and differ by platform).
        let top = all.first { $0.label == "A1" }!.frame.minY
        var out: [[String: Any]] = []
        // Texts and pictures by their label.
        for e in all {
            let name = e.elementType == .staticText ? e.label : ""
            let f = e.frame.offsetBy(dx: 0, dy: -top)
            guard !name.isEmpty, f.minY >= 0, f.maxX <= 360, !out.contains(where: { $0["label"] as? String == name }) else { continue }
            out.append(["label": name, "x": f.minX, "y": f.minY, "w": f.width, "h": f.height, "button": false])
        }
        if let path = ProcessInfo.processInfo.environment["RN_FRAMES_OUT"] {
            try JSONSerialization.data(withJSONObject: out, options: [.prettyPrinted, .sortedKeys])
                .write(to: URL(fileURLWithPath: path))
        }
        for m in Self.marks { XCTAssertTrue(out.contains { $0["label"] as? String == m }, "missing \(m)") }
    }
}
