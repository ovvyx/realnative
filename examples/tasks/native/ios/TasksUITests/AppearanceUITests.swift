import XCTest

/// The app's own color scheme: overrides the system, is kept across
/// launches, and "Auto" follows the device again. The simulator runs in light mode.
final class AppearanceUITests: XCTestCase {
    @MainActor
    func testChosenSchemeOverridesSystemAndSurvivesRelaunch() throws {
        let app = XCUIApplication()
        app.launch()
        app.tabBars.buttons["Settings"].tap()
        // A clean start: an earlier run may have left a choice.
        if app.buttons["Auto"].isEnabled { app.buttons["Auto"].tap() }
        XCTAssertTrue(app.staticTexts["Appearance: light"].waitForExistence(timeout: 5))
        app.buttons["Dark"].tap()
        XCTAssertTrue(app.staticTexts["Appearance: dark"].waitForExistence(timeout: 3))
        XCTAssertFalse(app.buttons["Dark"].isEnabled, "the chosen scheme")
        app.terminate()

        let again = XCUIApplication()
        again.launch()
        again.tabBars.buttons["Settings"].tap()
        XCTAssertTrue(again.staticTexts["Appearance: dark"].waitForExistence(timeout: 5))
        again.buttons["Light"].tap()
        XCTAssertTrue(again.staticTexts["Appearance: light"].waitForExistence(timeout: 3))
        again.buttons["Auto"].tap()
        XCTAssertTrue(again.staticTexts["Appearance: light"].waitForExistence(timeout: 3))
        XCTAssertFalse(again.buttons["Auto"].isEnabled)
    }
}
