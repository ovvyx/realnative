import XCTest

/// The `forms` module (`form_demo` screen): each control changes the setting in the logic (the
/// summary line), a disabled checkbox ignores taps, VoiceOver gets each control's role and state.
/// Twin: FormsTest (Android).
final class FormsTests: XCTestCase {
    private let start = "notify on · digest off · terms off · Medium · Metric · none"

    @MainActor private func launch() -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-rn-screen", "form_demo"]
        app.launch()
        XCTAssertTrue(app.staticTexts[start].waitForExistence(timeout: 10))
        return app
    }

    @MainActor private func summary(_ app: XCUIApplication, _ text: String) {
        XCTAssertTrue(app.staticTexts[text].waitForExistence(timeout: 3), "summary is not \(text)")
    }

    @MainActor
    func testSwitchAndCheckboxes() throws {
        let app = launch()
        let digest = app.switches["Weekly digest"]
        XCTAssertEqual(digest.value as? String, "0")
        digest.tap()
        summary(app, "notify on · digest on · terms off · Medium · Metric · none")
        XCTAssertEqual(digest.value as? String, "1")

        let notify = app.switches["Notifications"]
        XCTAssertEqual(notify.value as? String, "1")
        notify.tap()
        summary(app, "notify off · digest off · terms off · Medium · Metric · none")
        // Off with notifications: disabled.
        XCTAssertFalse(digest.isEnabled)
        digest.tap()
        sleep(1)
        XCTAssertTrue(app.staticTexts["notify off · digest off · terms off · Medium · Metric · none"].exists)

        app.switches["I accept the terms"].tap()
        summary(app, "notify off · digest off · terms on · Medium · Metric · none")
    }

    @MainActor
    func testRadioSegmentedAndSelect() throws {
        let app = launch()
        XCTAssertTrue(app.buttons["Medium"].isSelected)
        app.buttons["Large"].tap()
        summary(app, "notify on · digest off · terms off · Large · Metric · none")
        XCTAssertTrue(app.buttons["Large"].isSelected)
        XCTAssertFalse(app.buttons["Medium"].isSelected)

        app.buttons["Imperial"].tap()
        summary(app, "notify on · digest off · terms off · Large · Imperial · none")

        app.buttons["Choose a country"].tap()
        app.buttons["Kenya"].firstMatch.tap()
        summary(app, "notify on · digest off · terms off · Large · Imperial · Kenya")
        XCTAssertTrue(app.buttons["Kenya"].waitForExistence(timeout: 2), "the field shows the choice")
    }
}
