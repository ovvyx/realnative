import XCTest

/// `scroll(..)` and its settings: vertical and horizontal scrolling, buttons inside scroll views,
/// nested scroll views (both axes), `paging` and `scroll_enabled`. Drags are made by coordinates
/// (element `swipeUp()` did not move SwiftUI scroll views reliably). Twin: ShowcaseUiTest (Android).
final class ShowcaseUITests: XCTestCase {
    @MainActor private func launch() -> XCUIApplication {
        let app = XCUIApplication()
        app.launch()
        XCTAssertTrue(app.buttons["First"].waitForExistence(timeout: 10))
        return app
    }

    @MainActor private func drag(_ e: XCUIElement, dx: CGFloat = 0, dy: CGFloat = 0) {
        let start = e.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        start.press(forDuration: 0.05, thenDragTo: start.withOffset(CGVector(dx: dx, dy: dy)),
                    withVelocity: .slow, thenHoldForDuration: 0.3)
        sleep(1)
    }

    @MainActor
    func testSwipeOnButtonScrollsWithoutPressing() throws {
        let app = launch()
        let first = app.buttons["First"]
        let top = first.frame.minY
        drag(first, dy: -150)
        XCTAssertLessThan(first.frame.minY, top - 100, "the page did not scroll")
        XCTAssertTrue(app.staticTexts["Nothing tapped"].exists, "the swipe pressed the button")

        let last = app.buttons["Last"]
        for _ in 0..<5 where !last.isHittable { app.scrollViews.firstMatch.swipeUp() }
        XCTAssertTrue(last.isHittable)
        last.tap()
        XCTAssertTrue(app.staticTexts["Tapped: Last"].waitForExistence(timeout: 2))
    }

    @MainActor
    func testTapOnButtonInsideScroll() throws {
        let app = launch()
        app.buttons["First"].tap()
        XCTAssertTrue(app.staticTexts["Tapped: First"].waitForExistence(timeout: 2))
    }

    @MainActor
    func testHorizontalScrollWithButtons() throws {
        let app = launch()
        let chip = app.buttons["Chip 1"], first = app.buttons["First"]
        let x0 = chip.frame.minX, y0 = first.frame.minY
        drag(chip, dx: -150)
        XCTAssertLessThan(chip.frame.minX, x0 - 100, "the carousel did not scroll")
        XCTAssertEqual(first.frame.minY, y0, accuracy: 1, "a horizontal drag scrolled the page")
        XCTAssertTrue(app.staticTexts["Nothing tapped"].exists, "the drag pressed a chip")
        // Fully on screen, by frame: on iOS 18 `isHittable` throws for an element clipped by a scroll view.
        let end = app.buttons["Chip 8"], window = app.windows.firstMatch.frame
        func visible(_ e: XCUIElement) -> Bool { e.frame.minX >= window.minX && e.frame.maxX <= window.maxX }
        let row = app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: window.width * 0.8, dy: chip.frame.midY))
        for _ in 0..<5 where !visible(end) {
            row.press(forDuration: 0.05, thenDragTo: row.withOffset(CGVector(dx: -200, dy: 0)), withVelocity: .slow, thenHoldForDuration: 0.3)
            sleep(1)
        }
        XCTAssertTrue(visible(end))
        end.tap()
        XCTAssertTrue(app.staticTexts["Tapped: Chip"].waitForExistence(timeout: 2))
    }

    @MainActor
    func testVerticalDragOnCarouselScrollsPage() throws {
        let app = launch()
        let chip = app.buttons["Chip 1"], first = app.buttons["First"]
        let x0 = chip.frame.minX, y0 = first.frame.minY
        drag(chip, dy: -150)
        XCTAssertLessThan(first.frame.minY, y0 - 100, "the page did not scroll")
        XCTAssertEqual(chip.frame.minX, x0, accuracy: 1)
    }

    @MainActor
    func testScrollEnabled() throws {
        let app = launch()
        app.buttons["Lock carousel"].tap()
        let chip = app.buttons["Chip 1"]
        let x0 = chip.frame.minX
        drag(chip, dx: -150)
        XCTAssertEqual(chip.frame.minX, x0, accuracy: 1, "a locked carousel scrolled")
        app.buttons["Lock carousel"].tap()
        drag(chip, dx: -150)
        XCTAssertLessThan(chip.frame.minX, x0 - 100)
    }

    @MainActor
    func testPaging() throws {
        let app = launch()
        let p1 = app.staticTexts["Page 1"], p2 = app.staticTexts["Page 2"]
        let center = p1.frame.midX
        drag(p1, dx: -200)  // past half a page, slowly: settles on page 2
        XCTAssertEqual(p2.frame.midX, center, accuracy: 1, "did not settle on page 2")
        XCTAssertTrue(app.staticTexts["Paging: page 2"].waitForExistence(timeout: 3), "on_momentum_scroll_end did not report page 2")
        drag(p2, dx: 100)   // less than half a page back: settles on page 2 again
        XCTAssertEqual(p2.frame.midX, center, accuracy: 1, "did not settle back on page 2")
    }

    @MainActor
    func testNestedVerticalScroll() throws {
        let app = launch()
        reveal(app, app.staticTexts["Inner 3"])
        let inner = app.staticTexts["Inner 1"], first = app.buttons["First"]
        let y0 = inner.frame.minY, page0 = first.frame.minY
        drag(app.staticTexts["Inner 3"], dy: -60)
        XCTAssertLessThan(inner.frame.minY, y0 - 30, "the inner scroll view did not scroll")
        XCTAssertEqual(first.frame.minY, page0, accuracy: 1, "the page scrolled instead of the inner view")
    }

    /// `content_offset`, `on_content_size_change` and drag events with a payload (`ui.send_with`).
    @MainActor
    func testContentOffsetAndDragEvents() throws {
        let app = launch()
        XCTAssertTrue(app.staticTexts["Inner: offset"].waitForExistence(timeout: 5), "content_offset was not reported")
        reveal(app, app.staticTexts["Inner 3"])
        drag(app.staticTexts["Inner 3"], dy: -60)
        XCTAssertTrue(app.staticTexts["Inner: scrolled"].waitForExistence(timeout: 3), "drag events were not reported")
    }

    /// `content_inset(40, 0, 40, 0)`: at rest the top inset shows (offset -40); `scroll_to(0, 0)` brings the
    /// content start to the top; `scroll_to_end` stops with the bottom inset showing. The scroll view is
    /// 120 pt tall, 8 pt below the buttons; rows have 8 pt of padding around the text.
    @MainActor
    func testContentInset() throws {
        let app = launch()
        XCTAssertTrue(app.staticTexts["Inset: y=-40"].waitForExistence(timeout: 5), "initial offset was not -40")
        reveal(app, app.staticTexts["Inset 1"])
        let buttons = app.buttons["Inset to 0"], first = app.staticTexts["Inset 1"], last = app.staticTexts["Inset 6"]
        // Text frames sit a little inside their padding; measure that once (same on both edges).
        let start = first.frame.minY - buttons.frame.maxY
        XCTAssertEqual(start, 8 + 40 + 8, accuracy: 2.5, "top inset not shown")
        buttons.tap()
        XCTAssertTrue(app.staticTexts["Inset: y=0"].waitForExistence(timeout: 5), "scroll_to(0, 0) with insets")
        XCTAssertEqual(first.frame.minY - buttons.frame.maxY, start - 40, accuracy: 1, "content start not at the top")
        app.buttons["Inset to end"].tap()
        XCTAssertTrue(app.staticTexts["Inset: end"].waitForExistence(timeout: 5), "scroll_to_end with insets")
        XCTAssertEqual(last.frame.maxY - buttons.frame.maxY, (8 + 120 - 40) - (start - 48), accuracy: 1, "bottom inset not shown")
    }

    /// `center_content()`: a tile narrower than the scroll view sits in its middle (the page is symmetric).
    @MainActor
    func testCenterContent() throws {
        let app = launch()
        let tile = app.staticTexts["Centered"]
        XCTAssertTrue(tile.waitForExistence(timeout: 5))
        XCTAssertEqual(tile.frame.midX, app.windows.firstMatch.frame.midX, accuracy: 1)
    }

    /// `bounces` / `always_bounce`: held past the start, a bouncing scroll view reports a negative offset.
    /// Default edges bounce; `bounces(false)` does not; `always_bounce(true)` bounces content that fits.
    @MainActor
    func testBounces() throws {
        let app = launch()
        XCTAssertTrue(app.staticTexts["Edges: bounce=no stiff=no center=no"].waitForExistence(timeout: 5),
                      app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Edges:'")).firstMatch.label)
        reveal(app, app.staticTexts["Bounce 1"])
        drag(app.staticTexts["Bounce 1"], dx: 80)
        drag(app.staticTexts["Stiff 1"], dx: 80)
        drag(app.staticTexts["Centered"], dx: 80)
        XCTAssertTrue(app.staticTexts["Edges: bounce=yes stiff=no center=yes"].waitForExistence(timeout: 5),
                      app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Edges:'")).firstMatch.label)
    }

    /// `scroll_ref` methods and throttled `on_scroll`.
    @MainActor
    func testScrollMethodsAndOnScroll() throws {
        let app = launch()
        app.buttons["Flash"].tap()
        app.buttons["To end"].tap()
        XCTAssertTrue(app.staticTexts["Main: bottom"].waitForExistence(timeout: 5), "scroll_to_end / on_scroll")
        XCTAssertTrue(app.buttons["Last"].isHittable)
        app.buttons["To top"].tap()
        XCTAssertTrue(app.staticTexts["Main: top"].waitForExistence(timeout: 5), "scroll_to / on_scroll")
        XCTAssertTrue(app.buttons["First"].isHittable)
    }

    /// `on_momentum_scroll_begin` / `on_momentum_scroll_end` after a fling.
    @MainActor
    func testMomentumEvents() throws {
        let app = launch()
        // A flick: fast, released while moving (no hold), so the scroll view keeps gliding.
        let start = app.buttons["Lock carousel"].coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        start.press(forDuration: 0.01, thenDragTo: start.withOffset(CGVector(dx: 0, dy: -250)),
                    withVelocity: 2500, thenHoldForDuration: 0)
        let info = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Momentum'")).firstMatch
        XCTAssertTrue(app.staticTexts["Momentum: began, ended"].waitForExistence(timeout: 5), "got \(info.label)")
    }

    /// Scrolls the page (dragging in its middle) until `e` is well inside the screen.
    @MainActor private func reveal(_ app: XCUIApplication, _ e: XCUIElement) {
        let w = app.windows.firstMatch.frame
        // In the page's left margin: a drag there moves the page, not a scroll view inside it.
        let start = app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: 6, dy: w.height * 0.8))
        for _ in 0..<10 where !(e.frame.minY > w.minY + 200 && e.frame.maxY < w.maxY - 150) {
            start.press(forDuration: 0.05, thenDragTo: start.withOffset(CGVector(dx: 0, dy: -200)),
                        withVelocity: .slow, thenHoldForDuration: 0.3)
        }
        // Until the page is at rest: a touch on a still-moving scroll view goes to it (UIKit), not to a
        // scroll view inside it.
        var last = e.frame.minY
        for _ in 0..<20 {
            usleep(300_000)
            let now = e.frame.minY
            if abs(now - last) < 0.5 { break }
            last = now
        }
    }

    @MainActor private func flick(_ e: XCUIElement, dx: CGFloat) {
        let s = e.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        s.press(forDuration: 0.01, thenDragTo: s.withOffset(CGVector(dx: dx, dy: 0)), withVelocity: 2500, thenHoldForDuration: 0)
        sleep(3)
    }

    /// `snap_to_interval(100)`: a slow drag of 130 rests at 100; a fling rests on a multiple of 100.
    @MainActor
    func testSnapToInterval() throws {
        let app = launch()
        let s1 = app.staticTexts["Snap 1"]
        reveal(app, s1)
        let x0 = s1.frame.minX
        // From a tile further right: a touch dragged past the screen edge stops being tracked there.
        drag(app.staticTexts["Snap 3"], dx: -130)
        XCTAssertEqual(x0 - s1.frame.minX, 100, accuracy: 1)
        flick(app.staticTexts["Snap 3"], dx: -250)
        let off = x0 - s1.frame.minX, r = off.truncatingRemainder(dividingBy: 100)
        XCTAssertGreaterThan(off, 200, "the fling did not carry on")
        XCTAssertLessThan(min(r, 100 - r), 1, "rested at \(off), not on a multiple of 100")
    }

    /// `snap_to_offsets(&[250, 400])`: a slow drag of 200 rests at 250.
    @MainActor
    func testSnapToOffsets() throws {
        let app = launch()
        let o1 = app.staticTexts["Offset 1"]
        reveal(app, o1)
        let x0 = o1.frame.minX
        drag(app.staticTexts["Offset 3"], dx: -200)
        XCTAssertEqual(x0 - o1.frame.minX, 250, accuracy: 1)
    }

    /// `deceleration_rate(Deceleration::Fast)`: the same fling travels much less.
    @MainActor
    func testDecelerationRate() throws {
        let app = launch()
        let n1 = app.staticTexts["Normal 1"], f1 = app.staticTexts["Fast 1"]
        reveal(app, f1)
        let (n0, f0) = (n1.frame.minX, f1.frame.minX)
        flick(n1, dx: -150)
        flick(f1, dx: -150)
        let (dn, df) = (n0 - n1.frame.minX, f0 - f1.frame.minX)
        XCTAssertGreaterThan(dn, 150)
        XCTAssertLessThan(df, dn * 0.6, "fast \(df) vs normal \(dn)")
    }

    /// Pull to refresh: the pull calls `on_refresh`; `refreshing` (controlled by app logic) keeps the
    /// system indicator on and also shows it without a pull. Each step waits for XCUITest's idle
    /// timeout (60 s) while the spinner runs, so this test is slow.
    @MainActor
    func testPullToRefresh() throws {
        let app = launch()
        // UIRefreshControl is not an activity indicator to XCUITest, and element frames do not follow
        // the content when it moves below the indicator. Its title is in the tree: shown = the title is
        // below the top of the scroll view (hidden, it sits above it).
        let title = app.staticTexts["Pull to refresh"], scroll = app.scrollViews.firstMatch
        func shown() -> Bool { title.exists && title.frame.minY >= scroll.frame.minY - 1 }
        func wait(_ want: Bool) -> Bool {
            for _ in 0..<30 { if shown() == want { return true }; usleep(100_000) }
            return false
        }
        // While a refresh runs, the scroll view is still scrolling: its first tap only stops it
        // (UIScrollView). Tap again like a user would.
        func press(_ button: String, until done: () -> Bool) -> Bool {
            for _ in 0..<2 {
                app.buttons[button].tap()
                for _ in 0..<20 { if done() { return true }; usleep(100_000) }
            }
            return false
        }
        drag(app.buttons["First"], dy: 450)
        XCTAssertTrue(app.staticTexts["Refresh: 1 (refreshing)"].waitForExistence(timeout: 3), "on_refresh")
        XCTAssertTrue(wait(true), "no indicator while refreshing")
        XCTAssertTrue(press("Finish refresh") { app.staticTexts["Refresh: 1 (done)"].exists })
        XCTAssertTrue(wait(false), "indicator stayed after refreshing ended")
        // Shown without a pull (verified on screenshots: the system spinner; UIKit draws a refresh begun in
        // code in its default look, without the title): the app state, then it goes away again.
        XCTAssertTrue(press("Start refresh") { app.staticTexts["Refresh: 1 (refreshing)"].exists })
        XCTAssertTrue(press("Finish refresh") { app.staticTexts["Refresh: 1 (done)"].exists })
        XCTAssertTrue(wait(false), "indicator stayed after a programmatic refresh ended")
    }

    /// `refresh_enabled(false)`: a pull does nothing.
    @MainActor
    func testRefreshDisabled() throws {
        let app = launch()
        app.buttons["Lock carousel"].tap()
        drag(app.buttons["First"], dy: 450)
        sleep(1)
        XCTAssertTrue(app.staticTexts["Refresh: idle"].exists, "a pull refreshed although refresh_enabled is false")
    }
}

