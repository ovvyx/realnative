import XCTest

/// The `cards` module (`card_deck` screen): a tap turns the card over and back, a drag past a fifth
/// of its width answers, a short one springs back. Twin: CardDeckTest (Android).
final class CardDeckTests: XCTestCase {
    @MainActor private func launch() -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-rn-screen", "card_deck"]
        app.launch()
        XCTAssertTrue(app.staticTexts["Known 0 · Again 0"].waitForExistence(timeout: 10))
        return app
    }

    @MainActor private func drag(_ app: XCUIApplication, _ text: String, dx: CGFloat, velocity: XCUIGestureVelocity = .default) {
        let start = app.buttons[text].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        start.press(forDuration: 0.05, thenDragTo: start.withOffset(CGVector(dx: dx, dy: 0)), withVelocity: velocity, thenHoldForDuration: 0)
    }

    @MainActor
    func testTapTurnsTheCardOverAndBack() throws {
        let app = launch()
        // VoiceOver reads the card as one button: only the face shown (UI tests list hidden texts too).
        app.buttons["France"].tap()
        XCTAssertTrue(app.buttons["Paris"].waitForExistence(timeout: 2))
        XCTAssertFalse(app.buttons["France"].exists, "the front is still read while turned away")
        // The back takes the tap now (the front under it is out of reach).
        app.buttons["Paris"].tap()
        XCTAssertTrue(app.buttons["France"].waitForExistence(timeout: 2))
        XCTAssertFalse(app.buttons["Paris"].exists)
    }

    @MainActor
    func testDragsAnswerOrSpringBack() throws {
        let app = launch()
        // The card's place: the middle of the screen (the swipe hint may be moving it now).
        let x = app.windows.firstMatch.frame.midX
        drag(app, "France", dx: 30, velocity: .slow)
        sleep(1)
        XCTAssertTrue(app.staticTexts["Known 0 · Again 0"].exists, "a short drag answered")
        XCTAssertEqual(app.buttons["France"].frame.midX, x, accuracy: 1, "the card did not spring back")

        drag(app, "France", dx: 200)
        XCTAssertTrue(app.staticTexts["Known 1 · Again 0"].waitForExistence(timeout: 3))
        XCTAssertTrue(app.buttons["Japan"].waitForExistence(timeout: 3))

        drag(app, "Japan", dx: -200)
        XCTAssertTrue(app.staticTexts["Known 1 · Again 1"].waitForExistence(timeout: 3))
        XCTAssertTrue(app.buttons["Kenya"].waitForExistence(timeout: 3))
        // The new card is in place, not where the last one flew off to.
        sleep(1)
        XCTAssertEqual(app.buttons["Kenya"].frame.midX, x, accuracy: 1)
    }
}
