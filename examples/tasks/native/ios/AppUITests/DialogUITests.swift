import XCTest

/// System dialogs: `ui.confirm_destructive` (cancel keeps, confirm runs the handler), `ui.alert` driven
/// by the view model, and `ui.open_url`.
final class DialogUITests: XCTestCase {
    @MainActor
    func testConfirmAlertAndOpenUrl() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        XCTAssertTrue(app.buttons["Work · 1 task"].waitForExistence(timeout: 10))
        app.buttons["Work · 1 task"].tap()
        app.buttons["Delete project"].tap()
        let dialog = app.alerts["Delete this project?"]
        XCTAssertTrue(dialog.waitForExistence(timeout: 3))
        XCTAssertTrue(dialog.staticTexts["Its tasks are deleted too."].exists)
        dialog.buttons["Cancel"].tap()
        XCTAssertTrue(dialog.waitForNonExistence(timeout: 3))
        XCTAssertTrue(app.navigationBars["Work"].exists)

        // Alert shown by app logic; OK tells app logic it was seen (and it is not shown again).
        app.tabBars.buttons["Settings"].tap()
        app.buttons["About"].tap()
        let about = app.alerts["About"]
        XCTAssertTrue(about.waitForExistence(timeout: 3))
        XCTAssertTrue(about.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Tasks '")).firstMatch.exists)
        about.buttons["OK"].tap()
        XCTAssertTrue(about.waitForNonExistence(timeout: 3))

        app.buttons["Website"].tap()
        XCTAssertTrue(XCUIApplication(bundleIdentifier: "com.apple.mobilesafari").wait(for: .runningForeground, timeout: 10))
    }
}
