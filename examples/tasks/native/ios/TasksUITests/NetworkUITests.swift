import XCTest

/// App logic sends an HTTP request through the native stack (http recipe: URLSession) from an async
/// event; the button is disabled while it runs (`ui.busy()`).
final class NetworkUITests: XCTestCase {
    @MainActor
    func testHttpThroughNativeStack() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        app.tabBars.buttons["Settings"].tap()
        // A cached query fetches when the tab is shown and the screen updates without an event
        // (realnative_logic::Query + notify_ui); the button refetches and waits.
        XCTAssertTrue(app.staticTexts["Online"].waitForExistence(timeout: 15))
        app.buttons["Check connection"].tap()
        XCTAssertTrue(app.staticTexts["Online"].waitForExistence(timeout: 15))
    }
}
