import XCTest

/// Deep links (`.link(..)` in `#[rn::app]`, `[links]` in realnative.toml): a URL opened by the system
/// shows its screen with the parameters from the path, in the right tab, warm and cold.
final class DeepLinkUITests: XCTestCase {
    @MainActor
    func testLinksOpenScreensWarmAndCold() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        XCTAssertTrue(app.buttons["Home · 2 tasks"].waitForExistence(timeout: 10))
        // Opened by the system while the app runs (`XCUIApplication.open` would relaunch it).
        let open = { (url: String) in XCUIDevice.shared.system.open(URL(string: url)!) }

        // A route parameter from the path: pushed on the first tab's root.
        open("tasks://projects/work")
        XCTAssertTrue(app.navigationBars["Work"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["1 task"].exists)
        // Two parameters (String, Int64); the earlier screen is replaced.
        open("tasks://projects/home/tasks/1")
        XCTAssertTrue(app.navigationBars["Task 2 of 2"].waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(app.navigationBars["My projects"].waitForExistence(timeout: 3), "the tab root is below")
        // A tab root selects its tab.
        open("tasks://settings")
        XCTAssertTrue(app.navigationBars["Settings"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["Check connection"].exists, "the Settings tab is shown")
        // Not a link of the app: nothing changes.
        open("tasks://nowhere/1")
        XCTAssertTrue(app.navigationBars["Settings"].waitForExistence(timeout: 3))

        // Cold start through a link.
        app.terminate()
        app.open(URL(string: "tasks://projects/work")!)
        XCTAssertTrue(app.navigationBars["Work"].waitForExistence(timeout: 10))
    }
}
