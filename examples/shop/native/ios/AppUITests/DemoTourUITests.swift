import XCTest

/// A fixed walk through the shop for screen recordings: cold launch, fast grid scrolling, a product
/// page, the shelves, a jump to a deals section and the cart. `DEMO_BUNDLE` picks the app to walk
/// through (an app with the same screens and labels); by default this one. Not part of the regular
/// suite: it runs only with `DEMO_TOUR=1`.
final class DemoTourUITests: XCTestCase {
    @MainActor
    func testTour() throws {
        let env = ProcessInfo.processInfo.environment
        try XCTSkipUnless(env["DEMO_TOUR"] == "1", "set DEMO_TOUR=1 to walk through the shop")
        let app = env["DEMO_BUNDLE"].map { XCUIApplication(bundleIdentifier: $0) } ?? XCUIApplication()
        app.terminate()
        sleep(1)
        app.launch()
        XCTAssertTrue(app.staticTexts["Winter sale"].waitForExistence(timeout: 20))
        sleep(2)

        // The grid: fast flings down through hundreds of products, then back up.
        for _ in 0..<8 { app.swipeUp(velocity: .fast) }
        for _ in 0..<8 { app.swipeDown(velocity: .fast) }
        sleep(1)

        // A product: photos, add to cart, back.
        let product = any(app, "label == 'Arc Stool'")
        if product.waitForExistence(timeout: 5) { product.tap() }
        let add = any(app, "label == 'Add to cart' OR label BEGINSWITH 'In cart'")
        if add.waitForExistence(timeout: 5) {
            sleep(1)
            add.tap()
            sleep(1)
            app.swipeUp(velocity: .slow)
            sleep(1)
        }
        app.navigationBars.buttons.firstMatch.tap()
        sleep(1)

        // Shelves: down the list, one shelf sideways.
        tab(app, "Discover")
        sleep(2)
        for _ in 0..<5 { app.swipeUp(velocity: .fast) }
        app.swipeLeft(velocity: .fast)
        app.swipeLeft(velocity: .fast)
        sleep(1)

        // Deals: jump to a category, scroll within it.
        tab(app, "Deals")
        sleep(2)
        let chip = any(app, "label == 'Ceramics'")
        if chip.waitForExistence(timeout: 5) { chip.tap() }
        sleep(2)
        for _ in 0..<4 { app.swipeUp(velocity: .fast) }
        sleep(1)

        tab(app, "Cart")
        sleep(2)
    }

    /// About 20 seconds for a looping clip: launch, fast grid scrolling, a product, the shelves.
    @MainActor
    func testShortTour() throws {
        let env = ProcessInfo.processInfo.environment
        try XCTSkipUnless(env["DEMO_TOUR"] == "1", "set DEMO_TOUR=1 to walk through the shop")
        let app = env["DEMO_BUNDLE"].map { XCUIApplication(bundleIdentifier: $0) } ?? XCUIApplication()
        // Every gesture waits until the screen is still again: XCUITest inspects the app before each
        // action, which would show as a hitch if something were still moving.
        let settle: UInt32 = 2
        // DEMO_ATTACH=1: the app is already running (started by a profiler): walk through it as it is.
        if env["DEMO_ATTACH"] == "1" { app.activate() } else { app.terminate(); app.launch() }
        XCTAssertTrue(app.staticTexts["Winter sale"].waitForExistence(timeout: 20))
        sleep(settle)
        for _ in 0..<3 { app.swipeUp(velocity: .fast); sleep(settle) }
        for _ in 0..<2 { app.swipeDown(velocity: .fast); sleep(settle) }
        let product = any(app, "label == 'Arc Stool'")
        if product.waitForExistence(timeout: 5) { product.tap() }
        sleep(settle)
        let add = any(app, "label == 'Add to cart' OR label BEGINSWITH 'In cart'")
        if add.waitForExistence(timeout: 5) { add.tap() }
        sleep(settle)
        app.navigationBars.buttons.firstMatch.tap()
        sleep(settle)
        tab(app, "Discover")
        sleep(settle)
        for _ in 0..<2 { app.swipeUp(velocity: .fast); sleep(settle) }
        app.swipeLeft(velocity: .fast)
        sleep(settle)
    }

    /// Only the grid: six flings down, each until the list is still (for profiling scrolling).
    @MainActor
    func testGridFlings() throws {
        let env = ProcessInfo.processInfo.environment
        try XCTSkipUnless(env["DEMO_TOUR"] == "1", "set DEMO_TOUR=1")
        let app = env["DEMO_BUNDLE"].map { XCUIApplication(bundleIdentifier: $0) } ?? XCUIApplication()
        if env["DEMO_ATTACH"] == "1" { app.activate() } else { app.terminate(); app.launch() }
        XCTAssertTrue(app.staticTexts["Winter sale"].waitForExistence(timeout: 20))
        sleep(2)
        for _ in 0..<6 { app.swipeUp(velocity: .fast); sleep(2) }
    }

    /// How many accessibility elements the shop screen exposes (XCUITest snapshots them all before
    /// every action).
    @MainActor
    func testAccessibilityElementCount() throws {
        let env = ProcessInfo.processInfo.environment
        try XCTSkipUnless(env["DEMO_TOUR"] == "1", "set DEMO_TOUR=1")
        let app = env["DEMO_BUNDLE"].map { XCUIApplication(bundleIdentifier: $0) } ?? XCUIApplication()
        app.terminate()
        app.launch()
        XCTAssertTrue(app.staticTexts["Winter sale"].waitForExistence(timeout: 20))
        sleep(2)
        let all = app.descendants(matching: .any).count
        let texts = app.staticTexts.count, images = app.images.count, others = app.otherElements.count
        print("AX-COUNT all=\(all) staticTexts=\(texts) images=\(images) other=\(others)")
    }

    /// The first element with this label, whatever its type (a pressable may be a button or not).
    @MainActor private func any(_ app: XCUIApplication, _ format: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: format)).firstMatch
    }

    @MainActor private func tab(_ app: XCUIApplication, _ name: String) {
        let inBar = app.tabBars.buttons[name]
        if inBar.exists { inBar.tap(); return }
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", name)).firstMatch.tap()
    }
}
