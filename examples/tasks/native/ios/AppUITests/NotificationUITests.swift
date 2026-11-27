import XCTest

/// Local notifications (notifications recipe): permission, a notification 3 s later shown as a
/// banner while the app is open, and a tap on it opening its deep link.
final class NotificationUITests: XCTestCase {
    @MainActor
    func testReminderBannerOpensItsLink() throws {
        let app = XCUIApplication()
        let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        app.tabBars.buttons["Settings"].tap()
        app.buttons["Remind me"].tap()
        // The system asks once per install.
        let allow = springboard.buttons["Allow"]
        if allow.waitForExistence(timeout: 5) { allow.tap() }
        XCTAssertTrue(app.staticTexts["Reminder in 3 s"].waitForExistence(timeout: 5))

        let banner = springboard.descendants(matching: .any)
            .matching(NSPredicate(format: "label CONTAINS %@", "Prepare slides for Monday")).firstMatch
        XCTAssertTrue(banner.waitForExistence(timeout: 15), "the banner is shown")
        banner.tap()
        XCTAssertTrue(app.navigationBars["Work"].waitForExistence(timeout: 5), "the tap opened tasks://projects/work")
        XCTAssertTrue(app.staticTexts["1 task"].exists)
    }

    func testWeeklyReminderIsScheduledWithItsDataAndNextTime() throws {
        let app = XCUIApplication()
        let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        app.launch()
        app.tabBars.buttons["Settings"].tap()
        let weekly = app.buttons["Every Monday"]
        if !weekly.waitForExistence(timeout: 3) { app.swipeUp() }
        weekly.tap()
        let allow = springboard.buttons["Allow"]
        if allow.waitForExistence(timeout: 3) { allow.tap() }
        // App logic read it back from `pending()`: trigger, data, next showing within a week.
        XCTAssertTrue(app.staticTexts["Every Monday at 09:00"].waitForExistence(timeout: 5))
    }
}
