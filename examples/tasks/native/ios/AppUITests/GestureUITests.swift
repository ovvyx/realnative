import XCTest

/// Gestures: swipes (a short drag is not one), double tap, long press (the tap that ends it does
/// not run).
final class GestureUITests: XCTestCase {
    @MainActor
    func testSwipeCardDoubleTapAndLongPress() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        app.buttons["Home · 2 tasks"].tap()
        app.buttons["Open first task"].tap()
        XCTAssertTrue(app.navigationBars["Task 1 of 2"].waitForExistence(timeout: 3))

        let title = app.staticTexts["Buy milk"]
        // Swiped to the left: the next task, on the same screen.
        title.swipeLeft()
        XCTAssertTrue(app.navigationBars["Task 2 of 2"].waitForExistence(timeout: 3))
        XCTAssertTrue(app.staticTexts["Water plants"].exists)
        // To the right: the previous one.
        app.staticTexts["Water plants"].swipeRight()
        XCTAssertTrue(app.navigationBars["Task 1 of 2"].waitForExistence(timeout: 3))
        // A short drag is not a swipe: still the same task.
        let start = title.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        start.press(forDuration: 0.05, thenDragTo: start.withOffset(CGVector(dx: -40, dy: 0)))
        XCTAssertTrue(app.navigationBars["Task 1 of 2"].waitForExistence(timeout: 2))
        XCTAssertEqual(title.frame.minX, app.staticTexts["Buy milk"].frame.minX)

        // Double tap on the card: the note.
        XCTAssertFalse(app.staticTexts["2 liters"].exists)
        title.doubleTap()
        XCTAssertTrue(app.staticTexts["2 liters"].waitForExistence(timeout: 3))

        // Long press on a project: a sheet, and the tap that ends it does not push the screen.
        app.buttons["Back to projects"].tap()
        XCTAssertTrue(app.navigationBars["My projects"].waitForExistence(timeout: 3))
        app.buttons["Work · 1 task"].press(forDuration: 1.0)
        XCTAssertTrue(app.staticTexts["1 task"].waitForExistence(timeout: 3))
        app.swipeDown(velocity: .fast) // close the sheet
        XCTAssertTrue(app.navigationBars["My projects"].waitForExistence(timeout: 3))
        XCTAssertFalse(app.navigationBars["Work"].exists, "the long press did not also push")
    }
}
