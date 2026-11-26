import XCTest

/// Navigation (ADR-0013): typed stack routes, sheets, `then` / `then_if`, `pop_to_root`, system back,
/// tabs with their own stacks, and screens pulling fresh data after another screen changed it.
final class NavigationUITests: XCTestCase {
    @MainActor
    func testStackSheetAndRefresh() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        XCTAssertTrue(app.buttons["Home · 2 tasks"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.navigationBars["My projects"].exists)

        // Push with a typed parameter; the title comes from the view model.
        app.buttons["Home · 2 tasks"].tap()
        XCTAssertTrue(app.navigationBars["Home"].waitForExistence(timeout: 3))
        XCTAssertTrue(app.staticTexts["2 tasks"].exists)

        // Sheet with text fields: a rejected save keeps it open (`then_if` false), an accepted one
        // dismisses it. The word field has focus (`auto_focus`); return moves on, return in the last
        // field saves (`on_submit`).
        app.buttons["Add task"].tap()
        XCTAssertTrue(app.navigationBars["New task"].waitForExistence(timeout: 3))
        XCTAssertFalse(app.buttons["Save"].isEnabled)
        let field = { (p: String) in app.textFields.matching(NSPredicate(format: "placeholderValue == %@", p)).firstMatch }
        let word = field("Title"), translation = field("Note")
        XCTAssertTrue(word.waitForExistence(timeout: 3))
        word.tap()
        word.typeText("Buy milk")
        translation.tap()
        translation.typeText("2 liters")
        XCTAssertTrue(app.buttons["Save"].isEnabled)
        app.buttons["Save"].tap()
        XCTAssertTrue(app.staticTexts["“Buy milk” is already in the project"].waitForExistence(timeout: 2))
        XCTAssertTrue(app.navigationBars["New task"].exists)
        word.tap()
        word.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 8) + "Call Anna")
        XCTAssertFalse(app.staticTexts["“Buy milk” is already in the project"].exists)
        translation.tap()
        translation.typeText("\n")
        XCTAssertTrue(app.navigationBars["New task"].waitForNonExistence(timeout: 3))
        // The screen under the sheet pulls its data again.
        XCTAssertTrue(app.staticTexts["3 tasks"].waitForExistence(timeout: 3))

        // Two route parameters (String, Int64); a deeper stack; back to the first screen.
        app.buttons["Open first task"].tap()
        XCTAssertTrue(app.navigationBars["Task 1 of 3"].waitForExistence(timeout: 3))
        app.buttons["Next task"].tap()
        XCTAssertTrue(app.navigationBars["Task 2 of 3"].waitForExistence(timeout: 3))
        app.buttons["Back to projects"].tap()
        XCTAssertTrue(app.navigationBars["My projects"].waitForExistence(timeout: 3))
        XCTAssertTrue(app.buttons["Home · 3 tasks"].waitForExistence(timeout: 3))

        // System back button.
        app.buttons["Work · 1 task"].tap()
        XCTAssertTrue(app.navigationBars["Work"].waitForExistence(timeout: 3))
        app.navigationBars["Work"].buttons.firstMatch.tap()
        XCTAssertTrue(app.navigationBars["My projects"].waitForExistence(timeout: 3))
    }

    @MainActor
    func testTabsKeepTheirStacks() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        XCTAssertTrue(app.buttons["Work · 1 task"].waitForExistence(timeout: 10))
        app.buttons["Work · 1 task"].tap()
        XCTAssertTrue(app.navigationBars["Work"].waitForExistence(timeout: 3))

        app.tabBars.buttons["Settings"].tap()
        XCTAssertTrue(app.staticTexts["Total: 3 tasks"].waitForExistence(timeout: 3))
        app.tabBars.buttons["Projects"].tap()
        XCTAssertTrue(app.navigationBars["Work"].waitForExistence(timeout: 3))

        // `send(..).then(ui.pop())`: deleted in app logic, then back; other screens see the change.
        app.buttons["Delete project"].tap()
        XCTAssertTrue(app.alerts["Delete this project?"].waitForExistence(timeout: 3))
        app.alerts.buttons["Delete project"].tap()
        XCTAssertTrue(app.navigationBars["My projects"].waitForExistence(timeout: 3))
        XCTAssertTrue(app.buttons["Work · 1 task"].waitForNonExistence(timeout: 3))
        app.tabBars.buttons["Settings"].tap()
        XCTAssertTrue(app.staticTexts["Total: 2 tasks"].waitForExistence(timeout: 3))
    }
}
