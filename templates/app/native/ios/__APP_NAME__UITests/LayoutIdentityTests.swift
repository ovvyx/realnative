import XCTest

/// Cross-platform identity (ADR-0009) and accessibility audit of the start screen.
/// `testDumpFrames` writes every labelled element's frame (points) to `$RN_FRAMES_OUT`
/// (pass it as `TEST_RUNNER_RN_FRAMES_OUT`); the Android twin writes the same in dp.
final class LayoutIdentityTests: XCTestCase {
    /// Comparison window: 360 wide (the fixed debug width) and this high from the top of the screen, pt (= dp).
    static let window: CGFloat = 700

    @MainActor
    func testDumpFrames() throws {
        let app = XCUIApplication()
        app.launchArguments = ["-rn-width", "360"]
        app.launch()
        XCTAssertTrue(app.buttons["Increment"].waitForExistence(timeout: 10))
        var out: [[String: Any]] = []
        // Elements clipped by a scroll view are left out, as on Android (clipped bounds differ from size).
        let clipped = Self.clippedLabels(app)
        for e in app.descendants(matching: .any).allElementsBoundByIndex
        where !e.label.isEmpty && [.staticText, .button, .other].contains(e.elementType) && !clipped.contains(e.label) {
            let f = e.frame
            // Only what is fully visible in the shared comparison window (scrolled-out content and
            // system scroll indicators differ by platform, not by layout).
            guard f.minX >= 0, f.maxX <= 360, f.minY >= 0, f.maxY <= Self.window,
                  !e.label.contains("scroll bar") else { continue }
            out.append(["label": e.label, "x": f.minX, "y": f.minY, "w": f.width, "h": f.height,
                        "button": e.elementType == .button])
        }
        XCTAssertFalse(out.isEmpty)
        if let path = ProcessInfo.processInfo.environment["RN_FRAMES_OUT"] {
            try JSONSerialization.data(withJSONObject: out, options: [.prettyPrinted, .sortedKeys])
                .write(to: URL(fileURLWithPath: path))
        }
    }

    @MainActor
    func testAccessibilityAudit() throws {
        let app = XCUIApplication()
        app.launch()
        XCTAssertTrue(app.buttons["Increment"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.staticTexts["Hello from Rust"].isHeader)
        // Collect first, decide after: querying the element tree while the audit runs made it fail
        // with "Invalid target app" on iOS 18.
        var issues: [(type: XCUIAccessibilityAuditType, label: String, text: String)] = []
        try app.performAccessibilityAudit { issue in
            issues.append((issue.auditType, issue.element?.label ?? "", issue.compactDescription))
            return true
        }
        let clipped = Self.clippedLabels(app)
        for i in issues {
            // Contrast of an element scrolled out of view is measured against whatever is drawn at its
            // position (a false positive); it is checked when visible. Everything else is a failure.
            if i.type == .contrast && clipped.contains(i.label) { continue }
            XCTFail("accessibility audit: \(i.text) — '\(i.label)'")
        }
    }
}

extension LayoutIdentityTests {
    /// Labels of elements that are not fully inside a scroll view they belong to.
    @MainActor static func clippedLabels(_ app: XCUIApplication) -> Set<String> {
        var clipped = Set<String>()
        for sv in app.scrollViews.allElementsBoundByIndex {
            for e in sv.descendants(matching: .any).allElementsBoundByIndex where !e.label.isEmpty {
                if !sv.frame.insetBy(dx: -0.5, dy: -0.5).contains(e.frame) { clipped.insert(e.label) }
            }
        }
        return clipped
    }
}

private extension XCUIElement {
    var isHeader: Bool { (value(forKey: "traits") as? UInt64).map { $0 & UIAccessibilityTraits.header.rawValue != 0 } ?? false }
}
