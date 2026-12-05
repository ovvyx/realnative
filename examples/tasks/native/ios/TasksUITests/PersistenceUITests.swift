import XCTest

/// App logic keeps the projects in SQLite (storage recipe): a task added in one launch is there after the
/// app is terminated and launched again.
final class PersistenceUITests: XCTestCase {
    @MainActor
    func testTaskSurvivesRelaunch() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        app.buttons["Home · 2 tasks"].tap()
        app.buttons["Add task"].tap()
        let field = { (p: String) in app.textFields.matching(NSPredicate(format: "placeholderValue == %@", p)).firstMatch }
        XCTAssertTrue(field("Title").waitForExistence(timeout: 3))
        field("Title").tap()
        field("Title").typeText("Call Anna")
        field("Note").tap()
        field("Note").typeText("about the trip\n")
        XCTAssertTrue(app.staticTexts["3 tasks"].waitForExistence(timeout: 3))
        app.terminate()

        let again = XCUIApplication()
        again.launch()
        XCTAssertTrue(again.buttons["Home · 3 tasks"].waitForExistence(timeout: 10))
        again.buttons["Home · 3 tasks"].tap()
        XCTAssertTrue(again.staticTexts["about the trip"].waitForExistence(timeout: 3))
    }
}

/// The session token goes to the Keychain (storage recipe) and is there after a relaunch.
final class SecureStorageUITests: XCTestCase {
    @MainActor
    func testTokenSurvivesRelaunch() throws {
        let app = XCUIApplication()
        app.launch()
        app.tabBars.buttons["Settings"].tap()
        app.buttons["Sign out"].tap()
        XCTAssertTrue(app.staticTexts["Token: none"].waitForExistence(timeout: 5))
        app.buttons["Sign in"].tap()
        XCTAssertTrue(app.staticTexts["Token: saved"].waitForExistence(timeout: 5))
        app.terminate()
        let again = XCUIApplication()
        again.launch()
        again.tabBars.buttons["Settings"].tap()
        XCTAssertTrue(again.staticTexts["Token: saved"].waitForExistence(timeout: 5))
        again.buttons["Sign out"].tap()
        XCTAssertTrue(again.staticTexts["Token: none"].waitForExistence(timeout: 5))
    }
}

/// Preferences: the key-value store (sort order) and the language choice survive a relaunch.
final class PreferencesUITests: XCTestCase {
    @MainActor
    func testSortOrderSurvivesRelaunch() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        app.buttons["Home · 2 tasks"].tap()
        app.buttons["Add task"].tap()
        let title = app.textFields.matching(NSPredicate(format: "placeholderValue == %@", "Title")).firstMatch
        XCTAssertTrue(title.waitForExistence(timeout: 3))
        title.typeText("Call Anna\n")
        app.buttons["Save"].tap()
        XCTAssertTrue(app.staticTexts["3 tasks"].waitForExistence(timeout: 3))
        let above = { (a: String, b: String) in app.staticTexts[a].frame.minY < app.staticTexts[b].frame.minY }
        XCTAssertTrue(above("Water plants", "Call Anna"), "in the order added")
        app.buttons["Sort: added"].tap()
        XCTAssertTrue(app.buttons["Sort: A–Z"].waitForExistence(timeout: 3))
        XCTAssertTrue(above("Call Anna", "Water plants"), "by title")
        app.terminate()

        let again = XCUIApplication()
        again.launch()
        again.buttons["Home · 3 tasks"].tap()
        XCTAssertTrue(again.buttons["Sort: A–Z"].waitForExistence(timeout: 5))
        XCTAssertTrue(again.staticTexts["Call Anna"].frame.minY < again.staticTexts["Water plants"].frame.minY)
    }

    @MainActor
    func testLanguageChoiceSurvivesRelaunch() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        app.tabBars.buttons["Settings"].tap()
        app.buttons["Deutsch"].tap()
        XCTAssertTrue(app.tabBars.buttons["Einstellungen"].waitForExistence(timeout: 3))
        app.terminate()

        // Chosen in the app: German at the next start, although the device is English.
        let again = XCUIApplication()
        again.launch()
        XCTAssertTrue(again.tabBars.buttons["Einstellungen"].waitForExistence(timeout: 10))
        again.tabBars.buttons["Einstellungen"].tap()
        again.buttons["System"].tap()
        XCTAssertTrue(again.tabBars.buttons["Settings"].waitForExistence(timeout: 3))
        again.terminate()

        // "System" is remembered too: the device language again.
        let third = XCUIApplication()
        third.launch()
        XCTAssertTrue(third.tabBars.buttons["Settings"].waitForExistence(timeout: 10))
    }
}
