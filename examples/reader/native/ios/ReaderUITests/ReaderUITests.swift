import XCTest

/// The guide in the `pdf_view`: links, taps, the outline, paging, zoom (buttons, double tap, two
/// fingers), search, the layouts, the locked copy and the cover. Page points are turned into touches
/// by the scroll layout's geometry: a 420 × 595 pt page fitted to the view's width, 5 pt below its
/// top. Twin: ReaderUiTest (Android).
final class ReaderUITests: XCTestCase {
    private var app: XCUIApplication!

    /// Whether a text (or button title) starting with `prefix` is in the header or the controls. Never
    /// the whole app: PDFKit exposes every page's text to accessibility, and snapshots that large make
    /// the system quarantine XCTest's logging inside the app, which then crashes it.
    private func shown(_ prefix: String) -> Bool {
        for area in ["header", "controls"] {
            let within = app.descendants(matching: .any)[area].firstMatch.descendants(matching: .any)
            if within.matching(NSPredicate(format: "label CONTAINS %@", prefix)).firstMatch.exists { return true }
        }
        return false
    }

    @MainActor private func expect(_ prefix: String, file: StaticString = #filePath, line: UInt = #line) {
        let deadline = Date().addingTimeInterval(10)
        while Date() < deadline {
            if shown(prefix) { return }
            usleep(700_000)
        }
        let header = app.descendants(matching: .any)["header"].firstMatch.staticTexts.allElementsBoundByIndex.prefix(4).map { $0.label }
        XCTFail("no “\(prefix)”; header: \(header)", file: file, line: line)
    }

    private func gone(_ prefix: String, file: StaticString = #filePath, line: UInt = #line) {
        let deadline = Date().addingTimeInterval(10)
        while shown(prefix) && Date() < deadline { usleep(700_000) }
        XCTAssertFalse(shown(prefix), "“\(prefix)” is still there", file: file, line: line)
    }

    /// Taps a button of the controls (the lower part of the screen), scrolling them until it is in view.
    private func tap(_ label: String, file: StaticString = #filePath, line: UInt = #line) {
        // Within the controls: PDFKit shows the document's links as buttons too ("Getting there").
        let controls = app.descendants(matching: .any)["controls"]
        let button = controls.buttons[label].firstMatch
        XCTAssertTrue(button.waitForExistence(timeout: 10), "no button “\(label)”", file: file, line: line)
        // A keyboard on its way out moves everything: let it go first (a return closes it).
        let closing = Date().addingTimeInterval(3)
        while app.keyboards.firstMatch.exists && Date() < closing { usleep(200_000) }
        usleep(400_000)
        // Scroll it fully into the controls' visible part, above the keyboard if there is one: the tap
        // goes to its middle, and the controls' scrolled-out parts lie under the PDF and the screen edge.
        // Each check waits for the controls to stand still: a frame read while they glide (or while rows
        // appear or go, the password row, the keyboard) is already stale when the tap lands.
        let area = controls.frame
        let keyboard = app.keyboards.firstMatch
        let keyboardTop = keyboard.exists ? keyboard.frame.minY - 4 : .infinity
        let top = area.minY + 4
        // The controls reach the screen's bottom edge: keep clear of the home indicator.
        let bottom = min(area.maxY - 40, keyboardTop)
        for _ in 0..<16 {
            settle(button)
            let b = button.frame
            let dy: CGFloat = b.minY < top ? min(120, top - b.minY + 8) : b.maxY > bottom ? -min(120, b.maxY - bottom + 8) : 0
            if dy == 0 { break }
            let start = controls.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
            // A pan at a finger's pace, held at the end: no fling to glide on.
            start.press(forDuration: 0.1, thenDragTo: start.withOffset(CGVector(dx: 0, dy: dy)), withVelocity: .slow, thenHoldForDuration: 0.2)
        }
        // By coordinate, as a finger would: XCUITest's own hittability check counts the PDF view's
        // accessibility elements (its pages, also those scrolled out of it) as covering the controls.
        button.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
    }

    /// Waits until `e` keeps its place (up to 3 s). Few queries: each is a snapshot the app logs, and
    /// an app that logs too much is stopped by the system.
    private func settle(_ e: XCUIElement) {
        var frame = e.frame
        for _ in 0..<6 {
            usleep(500_000)
            let now = e.frame
            if now == frame { return }
            frame = now
        }
    }

    private var pdf: XCUIElement { app.descendants(matching: .any)["pdf"].firstMatch }

    /// A tap on page point (`x`, `y`) of the first page, scrolled to the top.
    private func tapPage(_ x: CGFloat, _ y: CGFloat) {
        // Let the previous tap's double-tap window pass, so this one counts on its own.
        usleep(400_000)
        let k = pdf.frame.width / 420
        pdf.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: x * k, dy: 5 + y * k)).tap()
    }

    @MainActor
    func testReadsTheGuide() throws {
        app = XCUIApplication()
        app.launch()
        expect("Opened Ridge Trail Guide")
        expect("Page 1 of 4 · 100 %")

        // A web link is reported, not opened; a tap elsewhere comes with page points.
        tapPage(150, 240)
        expect("Link to https://example.com/trails")
        tapPage(210, 270)
        expect("Tapped page 1 at")
        // A link to a page of the document moves there.
        tapPage(100, 196)
        expect("Page 4 of 4")

        tap("Previous")
        expect("Page 3 of 4")
        tap("Getting there")
        expect("Page 2 of 4")
        pdf.swipeUp()
        gone("Page 2 of 4")

        // Zoom: the app, a double tap, two fingers.
        tap("Zoom 200 %")
        expect("· 200 %")
        tap("Fit")
        expect("· 100 %")
        pdf.doubleTap()
        expect("· 200 %")
        tap("Fit")
        expect("· 100 %")
        pdf.pinch(withScale: 2, velocity: 2)
        gone("· 100 %")
        tap("Fit")
        expect("· 100 %")

        // Search: both matches are on page 4.
        // `test_id` names the input's container; the field is inside it.
        let query = app.descendants(matching: .any)["query"].textFields.firstMatch
        tap("Find")  // brings the field into view; an empty query finds nothing
        query.tap()
        query.typeText("water\n")
        tap("Find")
        expect("Match 1 of 2")
        expect("Page 4 of 4")
        tap("Next match")
        expect("Match 2 of 2")

        // One page at a time (pages turn upwards), then side by side: a swipe turns the page.
        tap("Contents")
        expect("Page 1 of 4")
        tap("Layout: scroll")
        expect("Layout: pages")
        pdf.swipeUp()
        expect("Page 2 of 4")
        tap("Layout: pages")
        expect("Layout: side by side")
        pdf.swipeLeft()
        gone("Page 2 of 4")
        tap("Layout: side by side")
        expect("Layout: scroll")

        // The locked copy: a wrong password, then the right one.
        tap("Locked copy")
        expect("This document needs a password")
        let password = app.descendants(matching: .any)["password"].secureTextFields.firstMatch
        password.tap()
        password.typeText("wrong\n")
        tap("Unlock")
        expect("Wrong password")
        password.tap()
        password.press(forDuration: 1.2)
        if app.menuItems["Select All"].waitForExistence(timeout: 2) { app.menuItems["Select All"].tap() }
        password.typeText(XCUIKeyboardKey.delete.rawValue)
        password.typeText("ridge\n")
        tap("Unlock")
        expect("Opened Ridge Trail Guide")

        tap("Draw the cover")
        expect("Cover drawn: 240 × 340 px")
    }
}
