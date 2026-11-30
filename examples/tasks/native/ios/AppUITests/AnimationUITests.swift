import XCTest

/// Animations (ADR-0008): `show_if` enters and leaves with its transition, `scale_when` and
/// `animate_size` follow the view model; the end states are checked (motion on screen recordings).
final class AnimationUITests: XCTestCase {
    @MainActor
    func testNoteEntersAndLeaves() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        app.buttons["Home · 2 tasks"].tap()
        app.buttons["Open first task"].tap()
        XCTAssertTrue(app.navigationBars["Task 1 of 2"].waitForExistence(timeout: 3))
        XCTAssertFalse(app.staticTexts["2 liters"].exists)
        app.buttons["Show note"].tap()
        XCTAssertTrue(app.staticTexts["2 liters"].waitForExistence(timeout: 3))
        app.buttons["Show note"].tap()
        XCTAssertTrue(app.staticTexts["2 liters"].waitForNonExistence(timeout: 3))
    }

    /// A tap on a scroll view inside a pressable is the pressable's (no keyboard up).
    @MainActor
    func testTapOnScrollInsidePressable() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        app.buttons["Home · 2 tasks"].tap()
        app.buttons["Open first task"].tap()
        XCTAssertTrue(app.navigationBars["Task 1 of 2"].waitForExistence(timeout: 3))
        let card = app.descendants(matching: .any)["Note card"].firstMatch
        XCTAssertTrue(card.waitForExistence(timeout: 3), app.debugDescription)
        // On the scroll view (the upper part), not on the control below it.
        let onScroll = card.coordinate(withNormalizedOffset: CGVector(dx: 0.8, dy: 0.25))
        onScroll.tap()
        XCTAssertTrue(app.staticTexts["2 liters"].waitForExistence(timeout: 3))
        onScroll.tap()
        XCTAssertTrue(app.staticTexts["2 liters"].waitForNonExistence(timeout: 3))
    }
}
