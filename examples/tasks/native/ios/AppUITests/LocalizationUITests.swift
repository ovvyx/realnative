import XCTest

/// Locon localization: the language switches inside the app at once — UI strings (tab bar, titles,
/// buttons) from the runtime table and app-logic text with plurals (`t!`) — without a restart.
final class LocalizationUITests: XCTestCase {
    @MainActor
    func testInstantLanguageSwitch() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        app.tabBars.buttons["Settings"].tap()
        XCTAssertTrue(app.staticTexts["Total: 3 tasks"].waitForExistence(timeout: 5))
        app.buttons["Deutsch"].tap()
        XCTAssertTrue(app.staticTexts["Gesamt: 3 Aufgaben"].waitForExistence(timeout: 3))
        XCTAssertTrue(app.staticTexts["Geladen: 30"].exists)
        XCTAssertTrue(app.navigationBars["Einstellungen"].exists)
        XCTAssertTrue(app.tabBars.buttons["Einstellungen"].exists)
        XCTAssertTrue(app.buttons["Verbindung prüfen"].exists)
        // Another tab: its strings and app-logic plurals (1 Aufgabe / 2 Aufgaben) are German too.
        app.tabBars.buttons["Projekte"].tap()
        XCTAssertTrue(app.navigationBars["Meine Projekte"].waitForExistence(timeout: 3))
        XCTAssertTrue(app.buttons["Home · 2 Aufgaben"].exists)
        XCTAssertTrue(app.buttons["Work · 1 Aufgabe"].exists)
        app.tabBars.buttons["Einstellungen"].tap()
        app.buttons["English"].tap()
        XCTAssertTrue(app.staticTexts["Total: 3 tasks"].waitForExistence(timeout: 3))
        XCTAssertTrue(app.tabBars.buttons["Settings"].exists)
    }
}
