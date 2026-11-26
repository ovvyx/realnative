import XCTest

/// Smoke test of the template app: taps go through Rust and come back as a new view model.
final class CounterUITests: XCTestCase {
    @MainActor
    func testIncrementGoesThroughRust() throws {
        let app = XCUIApplication()
        app.launchArguments = ["-rn-screen", "counter"]
        app.launch()
        XCTAssertTrue(app.staticTexts["Hello from Rust"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["Count: 0"].exists)
        XCTAssertFalse(app.buttons["Reset"].isEnabled)
        app.buttons["Increment"].tap()
        app.buttons["Increment"].tap()
        XCTAssertTrue(app.staticTexts["Count: 2"].waitForExistence(timeout: 2))
        XCTAssertTrue(app.buttons["Reset"].isEnabled)
        app.buttons["Details"].tap()
        XCTAssertTrue(app.staticTexts["2 is even"].waitForExistence(timeout: 2))
        app.buttons["Reset"].tap()
        XCTAssertTrue(app.staticTexts["Count: 0"].waitForExistence(timeout: 2))
    }

    /// `pressable(..).hit_shape(HitShape::Circle).hit_slop(8.0)` on a 32-pt icon: the touch area is a
    /// circle of radius 24 (32 / 2 + 8, which is also the 48-pt minimum), reaching outside the row.
    @MainActor
    func testTouchAreaOfRoundIconButton() throws {
        let app = XCUIApplication()
        app.launch()
        let info = app.buttons["Details"]
        XCTAssertTrue(info.waitForExistence(timeout: 5))
        // The accessibility frame is the touch area (48), centred on the 32-pt icon.
        XCTAssertEqual(info.frame.width, 48, accuracy: 0.5)
        let center = info.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        // Corner of the expanded box, outside the circle: no reaction.
        center.withOffset(CGVector(dx: -21, dy: -21)).tap()
        XCTAssertFalse(app.staticTexts["0 is even"].waitForExistence(timeout: 1))
        // 6 pt right of the visible circle (outside the row): inside the touch area.
        center.withOffset(CGVector(dx: 22, dy: 0)).tap()
        XCTAssertTrue(app.staticTexts["0 is even"].waitForExistence(timeout: 2))
    }
}
