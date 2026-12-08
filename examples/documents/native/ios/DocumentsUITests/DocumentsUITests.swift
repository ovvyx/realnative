import XCTest

/// The `files` module against the system screens: a note saved as a file, shared (copied, then the
/// sheet closed), saved to On My iPhone with the document picker, removed, imported back from there
/// and shown in Quick Look. Twin: DocumentsUiTest (Android).
final class DocumentsUITests: XCTestCase {
    private func label(_ app: XCUIApplication, _ prefix: String) -> XCUIElement {
        app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH %@", prefix)).firstMatch
    }

    @MainActor
    func testNoteSharedSavedImportedAndOpened() throws {
        let app = XCUIApplication()
        app.launch()
        XCTAssertTrue(app.buttons["Import documents"].waitForExistence(timeout: 10))
        // A clean start: documents left by an earlier run.
        while app.buttons["Remove"].firstMatch.exists {
            app.buttons["Remove"].firstMatch.tap()
            sleep(1)
        }
        XCTAssertTrue(app.staticTexts["No documents yet."].waitForExistence(timeout: 5))

        let field = app.textFields["Write a note"]
        field.tap()
        field.typeText("Packing list")
        app.buttons["Save as file"].tap()
        XCTAssertTrue(app.staticTexts["Saved Packing list.txt"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["12 bytes · text/plain"].exists)

        // Share: "Copy" completes the share; closing the sheet does not.
        app.buttons["Share"].firstMatch.tap()
        XCTAssertTrue(app.cells["Copy"].waitForExistence(timeout: 10))
        app.cells["Copy"].tap()
        XCTAssertTrue(app.staticTexts["Shared"].waitForExistence(timeout: 5))
        app.buttons["Share"].firstMatch.tap()
        XCTAssertTrue(app.cells["Copy"].waitForExistence(timeout: 10))
        if app.buttons["Close"].exists {
            app.buttons["Close"].tap()
        } else {
            // iOS 26 and later: no close button; a tap above the sheet closes it.
            app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.08)).tap()
        }
        XCTAssertTrue(app.staticTexts["Not shared"].waitForExistence(timeout: 5))

        // Save a copy to On My iPhone.
        app.buttons["Save a copy"].firstMatch.tap()
        XCTAssertTrue(app.buttons["Save"].waitForExistence(timeout: 10))
        app.buttons["Save"].tap()
        // A copy from an earlier run: keep both (the simulator cannot move the old one to the trash).
        if app.buttons["Keep Both"].waitForExistence(timeout: 3) { app.buttons["Keep Both"].tap() }
        XCTAssertTrue(app.staticTexts["Saved a copy of Packing list.txt"].waitForExistence(timeout: 10))

        app.buttons["Remove"].firstMatch.tap()
        XCTAssertTrue(app.staticTexts["No documents yet."].waitForExistence(timeout: 5))

        // Import it back: the picker opens on Recents, newest first. Several may be picked: select, then Open.
        app.buttons["Import documents"].tap()
        let item = app.cells.matching(NSPredicate(format: "identifier BEGINSWITH %@", "Packing list")).firstMatch
        XCTAssertTrue(item.waitForExistence(timeout: 10))
        // The picker enables Open once the selection registers; a tap while it still loads is lost.
        let open = app.buttons["Open"].firstMatch
        let ready = NSPredicate(format: "exists == true AND enabled == true")
        for _ in 0..<3 where !(open.exists && open.isEnabled) {
            item.tap()
            _ = XCTWaiter.wait(for: [expectation(for: ready, evaluatedWith: open)], timeout: 3)
        }
        open.tap()
        XCTAssertTrue(label(app, "Imported Packing list").waitForExistence(timeout: 10))
        XCTAssertTrue(app.staticTexts["12 bytes · text/plain"].waitForExistence(timeout: 5))

        // Quick Look; the event completes when it closes.
        app.buttons["Open"].firstMatch.tap()
        // "Done" on iOS 18, "close" on iOS 26 and later: the same identifier.
        let done = app.buttons["QLOverlayDoneButtonAccessibilityIdentifier"]
        XCTAssertTrue(done.waitForExistence(timeout: 10))
        done.tap()
        XCTAssertTrue(app.buttons["Import documents"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["Import documents"].isEnabled)
    }
}
