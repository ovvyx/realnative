import XCTest

/// Images: a bundled asset (PNG at 3x) and a remote one take exactly the box they are given; tab bar
/// icons come from the same assets. The pixels are checked on screenshots (see the step report).
final class ImageUITests: XCTestCase {
    @MainActor
    func testImageBoxesAndTabIcons() throws {
        let app = XCUIApplication()
        app.launchEnvironment["TASKS_RESET"] = "1"
        app.launch()
        XCTAssertTrue(app.buttons["Home · 2 tasks"].waitForExistence(timeout: 10))
        app.buttons["Home · 2 tasks"].tap()
        let picture = app.descendants(matching: .any)["Project picture"]
        XCTAssertTrue(picture.waitForExistence(timeout: 3))
        XCTAssertEqual(picture.frame.width, 96, accuracy: 0.5)
        XCTAssertEqual(picture.frame.height, 96, accuracy: 0.5)
        attach(app, "set-detail")

        app.tabBars.buttons["Settings"].tap()
        let logo = app.descendants(matching: .any)["Logo"]
        XCTAssertTrue(logo.waitForExistence(timeout: 5))
        XCTAssertEqual(logo.frame.width, 136, accuracy: 0.5)
        XCTAssertEqual(logo.frame.height, 46, accuracy: 0.5)
        sleep(3) // network
        attach(app, "profile")
    }

    @MainActor private func attach(_ app: XCUIApplication, _ name: String) {
        let shot = XCTAttachment(screenshot: app.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
        if let dir = ProcessInfo.processInfo.environment["RN_SHOTS_DIR"] {
            try? app.screenshot().pngRepresentation.write(to: URL(fileURLWithPath: "\(dir)/ios-\(name).png"))
        }
    }
}
