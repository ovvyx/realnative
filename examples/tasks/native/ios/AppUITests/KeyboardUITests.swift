import XCTest

/// Keyboard avoidance: the screen shrinks above the software keyboard, so the actions at the bottom
/// of the add-task sheet stay visible and tappable while a field is focused.
final class KeyboardUITests: XCTestCase {
    @MainActor
    func testActionsStayAboveKeyboard() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        XCTAssertTrue(app.buttons["Home · 2 tasks"].waitForExistence(timeout: 10))
        app.buttons["Home · 2 tasks"].tap()
        app.buttons["Add task"].tap()
        XCTAssertTrue(app.navigationBars["New task"].waitForExistence(timeout: 3))

        let keyboard = app.keyboards.firstMatch
        XCTAssertTrue(keyboard.waitForExistence(timeout: 5), "auto_focus shows the software keyboard")
        // With "Connect Hardware Keyboard" on, the software keyboard exists but sits below the screen,
        // and there is nothing to avoid. The simulator turns it on by itself at times (seen on iOS 18.1
        // in long suites): skip rather than pass without checking.
        let onScreen = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in keyboard.frame.minY < app.frame.maxY - 100 }, object: nil)
        if XCTWaiter().wait(for: [onScreen], timeout: 5) != .completed {
            throw XCTSkip("software keyboard off screen (simulator: I/O > Keyboard > Connect Hardware Keyboard is on)")
        }
        let title = app.textFields.matching(NSPredicate(format: "placeholderValue == %@", "Title")).firstMatch
        title.typeText("Book flights")
        let save = app.buttons["Save"], cancel = app.buttons["Cancel"]
        // Wait for the keyboard animation to settle.
        let settled = expectation(for: NSPredicate { _, _ in
            cancel.frame.maxY <= keyboard.frame.minY
        }, evaluatedWith: nil)
        wait(for: [settled], timeout: 3)
        XCTAssertTrue(save.isHittable)
        XCTAssertTrue(cancel.isHittable)
        // Pinned to the bottom: right above the keyboard, not left at the top of the sheet.
        // (The keyboard element leaves out the suggestion bar above it, about 44 pt.)
        XCTAssertLessThan(keyboard.frame.minY - cancel.frame.maxY, 80)

        XCTAssertTrue(save.isEnabled, app.debugDescription)
        save.tap()
        XCTAssertTrue(app.navigationBars["New task"].waitForNonExistence(timeout: 3), app.debugDescription)
        XCTAssertTrue(app.staticTexts["3 tasks"].waitForExistence(timeout: 3))
    }

    /// A tap in the scroll view beside the fields ends editing (the keyboard goes); a tap on a field
    /// starts it again and it stays. Checked by the field's focus, so it holds with a hardware keyboard.
    @MainActor
    func testTapBesideTheFieldsEndsEditing() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        XCTAssertTrue(app.buttons["Home · 2 tasks"].waitForExistence(timeout: 10))
        app.buttons["Home · 2 tasks"].tap()
        app.buttons["Add task"].tap()
        XCTAssertTrue(app.navigationBars["New task"].waitForExistence(timeout: 3))
        let title = app.textFields.matching(NSPredicate(format: "placeholderValue == %@", "Title")).firstMatch
        let focused = { (title.value(forKey: "hasKeyboardFocus") as? Bool) ?? false }
        let until = { (want: Bool) in
            XCTWaiter().wait(for: [XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in focused() == want }, object: nil)], timeout: 3) == .completed
        }
        XCTAssertTrue(until(true), "auto_focus")
        app.windows.firstMatch.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.42)).tap()
        XCTAssertTrue(until(false), "a tap beside the fields ends editing")
        title.tap()
        XCTAssertTrue(until(true))
        Thread.sleep(forTimeInterval: 1)
        XCTAssertTrue(focused(), "a tap on a field keeps it focused")
        // Buttons in the screen still take their taps.
        title.typeText("Book flights")
        app.buttons["Save"].tap()
        XCTAssertTrue(app.staticTexts["3 tasks"].waitForExistence(timeout: 3))
    }
}
