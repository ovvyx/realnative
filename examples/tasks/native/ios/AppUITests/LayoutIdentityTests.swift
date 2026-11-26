import XCTest

/// Cross-platform identity (ADR-0009) and accessibility audit of the start screen.
/// `testDumpFrames` writes every labelled element's frame (points) to `$RN_FRAMES_OUT`
/// (pass it as `TEST_RUNNER_RN_FRAMES_OUT`); the Android twin writes the same in dp.
final class LayoutIdentityTests: XCTestCase {
    /// Comparison window: 360 wide (the fixed debug width) and this high from the top of the screen, pt (= dp).
    static let window: CGFloat = 560 // above the tab bar, which is native and differs

    @MainActor
    func testDumpFrames() throws {
        let app = XCUIApplication()
        app.launchArguments = ["-rn-width", "360"]
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        XCTAssertTrue(app.buttons["Home · 2 tasks"].waitForExistence(timeout: 10))
        // Navigation bars are native and differ by platform: frames are measured from the page
        // content's top (the first project button, 16 pt below it).
        let top = app.buttons["Home · 2 tasks"].frame.minY - 16
        var out: [[String: Any]] = []
        // Elements clipped by a scroll view are left out, as on Android (clipped bounds differ from size).
        let root = try app.snapshot()
        let clipped = Self.clippedLabels(root)
        for e in Self.all(root)
        where !e.label.isEmpty && [.staticText, .button, .other].contains(e.elementType) && !clipped.contains(e.label) {
            let f = e.frame.offsetBy(dx: 0, dy: -top)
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
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        XCTAssertTrue(app.buttons["Home · 2 tasks"].waitForExistence(timeout: 10))
        // Collect first, decide after: querying the element tree while the audit runs made it fail
        // with "Invalid target app" on iOS 18.
        var issues: [(type: XCUIAccessibilityAuditType, label: String, text: String)] = []
        let collect = { (issue: XCUIAccessibilityAuditIssue) -> Bool in
            issues.append((issue.auditType, issue.element?.label ?? "", issue.compactDescription))
            return true
        }
        do {
            try app.performAccessibilityAudit(for: .all, collect)
        } catch let e as NSError where e.domain == "com.apple.accessibilityAudit" && e.code == -902 {
            // iOS 18: "Invalid target app" when the audit runs on the runner's first app launch
            // (it passes after any earlier test). A second launch works.
            app.terminate()
            app.launch()
            _ = app.wait(for: .runningForeground, timeout: 10)
            issues.removeAll()
            try app.performAccessibilityAudit(for: .all, collect)
        }
        let clipped = Self.clippedLabels(try app.snapshot())
        for i in issues {
            // Contrast of an element scrolled out of view is measured against whatever is drawn at its
            // position (a false positive); it is checked when visible. Everything else is a failure.
            if i.type == .contrast && clipped.contains(i.label) { continue }
            XCTFail("accessibility audit: \(i.text) — '\(i.label)'")
        }
    }
}

extension LayoutIdentityTests {
    /// The whole tree from one snapshot. Querying elements one by one costs a snapshot each, which took
    /// minutes (and lost the app connection) on iOS 18 for a long screen.
    static func all(_ s: XCUIElementSnapshot) -> [XCUIElementSnapshot] {
        [s] + s.children.flatMap { all($0) }
    }

    /// Labels of elements that are not fully inside a scroll view they belong to.
    static func clippedLabels(_ root: XCUIElementSnapshot) -> Set<String> {
        var clipped = Set<String>()
        for sv in all(root) where sv.elementType == .scrollView {
            for e in all(sv).dropFirst() where !e.label.isEmpty {
                if !sv.frame.insetBy(dx: -0.5, dy: -0.5).contains(e.frame) { clipped.insert(e.label) }
            }
        }
        return clipped
    }
}

private extension XCUIElement {
    var isHeader: Bool { (value(forKey: "traits") as? UInt64).map { $0 & UIAccessibilityTraits.header.rawValue != 0 } ?? false }
}
