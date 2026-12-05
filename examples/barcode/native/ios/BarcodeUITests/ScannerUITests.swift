import XCTest

/// The scanner's screens without a camera (the simulator has none): the scanner with its photo
/// button, the history tab and its empty state. Twin: ScannerUiTest (Android).
final class ScannerUITests: XCTestCase {
    @MainActor
    func testScannerAndEmptyHistory() throws {
        let app = XCUIApplication()
        app.launchArguments = ["-AppleLanguages", "(en)"]
        // The camera prompt: answered, so it does not cover the screen.
        addUIInterruptionMonitor(withDescription: "Camera") { alert in
            alert.buttons.element(boundBy: 0).tap()
            return true
        }
        app.launch()
        XCTAssertTrue(app.buttons["Scan a photo"].waitForExistence(timeout: 10))
        app.tap() // lets the interruption monitor run
        app.buttons["History"].tap()
        XCTAssertTrue(app.staticTexts["Codes you scan show up here. They stay on this device."].waitForExistence(timeout: 5))
        app.buttons["Scan"].tap()
        XCTAssertTrue(app.buttons["Scan a photo"].waitForExistence(timeout: 5))
    }
}
