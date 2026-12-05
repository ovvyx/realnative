import XCTest

/// `list(..)`: rows from view-model data keyed by `id`, header, events carrying the
/// row's id, `on_end_reached` paging and pull to refresh.
final class ListUITests: XCTestCase {
    @MainActor
    func testRowsHeaderAndRowEvents() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        XCTAssertTrue(app.staticTexts["2 projects"].waitForExistence(timeout: 10))
        app.buttons["Home · 2 tasks"].tap()
        XCTAssertTrue(app.staticTexts["Water plants"].waitForExistence(timeout: 3))
        // The row's button sends `DeleteTask(row.id)`.
        app.buttons["Buy milk"].tap()
        XCTAssertTrue(app.staticTexts["1 task"].waitForExistence(timeout: 3))
        XCTAssertFalse(app.staticTexts["Buy milk"].exists)
        XCTAssertTrue(app.staticTexts["Water plants"].exists)
    }

    @MainActor
    func testEndReachedLoadsPagesAndRefreshResets() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        app.tabBars.buttons["Settings"].tap()
        XCTAssertTrue(app.staticTexts["Loaded 30"].waitForExistence(timeout: 5))
        // Rows are built lazily: the last one is not there until scrolled to.
        XCTAssertFalse(app.staticTexts["Activity 90"].exists)
        for _ in 0..<12 where !app.staticTexts["Activity 90"].exists {
            app.swipeUp(velocity: .fast)
        }
        XCTAssertTrue(app.staticTexts["Activity 90"].waitForExistence(timeout: 3))
        for _ in 0..<15 where !app.staticTexts["Loaded 90"].isHittable {
            app.swipeDown(velocity: .fast)
        }
        XCTAssertTrue(app.staticTexts["Loaded 90"].exists)
        // Pull to refresh from the top (a slow drag held at the end, as a user pulls): first page again.
        app.swipeDown(velocity: .fast)
        let start = app.staticTexts["Loaded 90"].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        start.press(forDuration: 0.05, thenDragTo: start.withOffset(CGVector(dx: 0, dy: 450)),
                    withVelocity: .slow, thenHoldForDuration: 0.3)
        XCTAssertTrue(app.staticTexts["Loaded 30"].waitForExistence(timeout: 5))
    }
}
