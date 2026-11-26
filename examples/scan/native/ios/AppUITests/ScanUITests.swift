import XCTest

/// End to end: button → app logic (Rust) → PhotoPicker adapter (system picker) → TextRecognizer
/// adapter (Vision) → app logic → view model.
/// Needs the test photo as the newest image in the simulator library:
/// `xcrun simctl addmedia <device> words.png` (black text "Hello" / "Native World" on white).
final class ScanUITests: XCTestCase {
    @MainActor
    func testScanWordsFromPickedPhoto() throws {
        let app = XCUIApplication()
        app.launch()
        app.buttons["Choose photo"].tap()

        // The system picker runs out of process; the newest photo comes first in its grid.
        let newest = app.images.matching(identifier: "PXGGridLayout-Info").firstMatch
        XCTAssertTrue(newest.waitForExistence(timeout: 30), "photo picker did not appear")
        // Out-of-process elements report "not hittable"; tap the element's centre instead.
        newest.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()

        XCTAssertTrue(app.staticTexts["hello, native, world"].waitForExistence(timeout: 20))
        XCTAssertTrue(app.staticTexts["3 words"].exists)
        XCTAssertTrue(app.buttons["Choose photo"].isEnabled)

        app.buttons["Clear"].tap()
        XCTAssertTrue(app.staticTexts["hello, native, world"].waitForNonExistence(timeout: 5))
    }

    @MainActor
    func testCancelledPick() throws {
        let app = XCUIApplication()
        app.launch()
        app.buttons["Choose photo"].tap()
        let cancel = app.navigationBars["Photos"].buttons["Cancel"]
        XCTAssertTrue(cancel.waitForExistence(timeout: 30), "photo picker did not appear")
        XCTAssertTrue(app.staticTexts["Scanning…"].exists)
        cancel.tap()
        XCTAssertTrue(app.staticTexts["No photo selected"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.staticTexts["Scanning…"].exists)
    }
}
