import XCTest

/// The shop's lists: visible rows reported to app logic and `scroll_to_index`, a section list with
/// sticky headers and `scroll_to_section`, scroll events driving a bar of the app's own, a horizontal
/// grid, and new rows on top after pull to refresh. Twin of the Android `ListsUiTest`.
final class ListsUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    @MainActor private func launch() -> XCUIApplication {
        let app = XCUIApplication()
        app.launch()
        // A system alert of the simulator (not the app's) would take the taps.
        let alert = XCUIApplication(bundleIdentifier: "com.apple.springboard").buttons["Not Now"]
        if alert.waitForExistence(timeout: 2) { alert.tap() }
        return app
    }

    @MainActor private func seen(_ app: XCUIApplication) -> XCUIElement {
        app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Showing '")).firstMatch
    }

    @MainActor
    func testTheGridReportsVisibleProductsAndScrollsBackToTheTop() throws {
        let app = launch()
        let label = seen(app)
        XCTAssertTrue(label.waitForExistence(timeout: 10))
        XCTAssertTrue(label.label.hasPrefix("Showing 1–"), label.label)
        for _ in 0..<4 { app.swipeUp(velocity: .fast) }
        let moved = NSPredicate(format: "NOT (label BEGINSWITH 'Showing 1–')")
        expectation(for: moved, evaluatedWith: label)
        waitForExpectations(timeout: 5)
        app.buttons["Top"].tap()
        expectation(for: NSPredicate(format: "label BEGINSWITH 'Showing 1–'"), evaluatedWith: label)
        waitForExpectations(timeout: 5)
    }

    @MainActor
    func testSectionsJumpToACategoryAndKeepTheirHeaderOnTop() throws {
        let app = launch()
        app.tabBars.buttons["Deals"].tap()
        XCTAssertTrue(app.staticTexts["Lamps"].waitForExistence(timeout: 10))
        let chips = app.buttons["Lamps"].frame
        // The chip jumps to its section: the header right under the chips.
        app.buttons["Ceramics"].tap()
        // The header is the topmost "Ceramics" text (rows show their category too).
        func top() -> CGRect? {
            app.staticTexts.matching(identifier: "Ceramics").allElementsBoundByIndex
                .map(\.frame).filter { $0.minY > chips.maxY - 1 }.min { $0.minY < $1.minY }
        }
        sleep(2)
        let header = try XCTUnwrap(top())
        XCTAssertLessThan(abs(header.minY - chips.maxY), 80, "header at \(header), chips at \(chips)")
        // Scrolling on within the section: the header stays where it is (sticky).
        app.swipeUp(velocity: .slow)
        sleep(1)
        let after = try XCTUnwrap(top())
        XCTAssertLessThan(abs(after.minY - header.minY), 2, "header moved to \(after)")
    }

    @MainActor
    func testQuickPicksAreATwoRowGridAndRefreshAddsAShelfOnTop() throws {
        let app = launch()
        app.tabBars.buttons["Discover"].tap()
        let title = app.staticTexts["Quick picks"]
        XCTAssertTrue(title.waitForExistence(timeout: 10))
        // The first column of the grid: two picks one above the other.
        let below = title.frame.maxY
        let picks = app.buttons.allElementsBoundByIndex
            .map(\.frame)
            .filter { $0.minY > below && $0.minY < below + 140 && $0.width > 150 }
            .sorted { ($0.minX, $0.minY) < ($1.minX, $1.minY) }
        XCTAssertGreaterThanOrEqual(picks.count, 2, "\(picks)")
        XCTAssertLessThan(abs(picks[0].minX - picks[1].minX), 1, "\(picks)")
        XCTAssertGreaterThan(picks[1].minY, picks[0].maxY, "\(picks)")
        // Pull to refresh (a slow drag held at the end, as a user pulls): new arrivals on top, shown.
        let start = title.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        start.press(forDuration: 0.05, thenDragTo: start.withOffset(CGVector(dx: 0, dy: 450)),
                    withVelocity: .slow, thenHoldForDuration: 0.3)
        let arrivals = app.staticTexts["Just in: drop 1"]
        XCTAssertTrue(arrivals.waitForExistence(timeout: 5))
        XCTAssertTrue(arrivals.isHittable)
    }
}
