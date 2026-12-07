import XCTest

/// The meeting (Sunday, March 29, 2026, 09:30 in Berlin, the day Berlin moves to summer time) in five
/// cities, formatted by ICU4X in the app's language, then once more by the system's formatters.
final class TimeZonesUITests: XCTestCase {
    /// ICU writes a narrow no-break space before AM / PM.
    private let nnbsp = "\u{202F}"

    @MainActor
    func testMeetingInEveryCityAndLanguage() throws {
        let app = XCUIApplication()
        // A US English device, whatever the simulator is set to: the expected texts depend on the region.
        app.launchArguments = ["-rn-screen", "meeting", "-AppleLanguages", "(en-US)", "-AppleLocale", "en_US"]
        app.launch()
        // The language chosen in an earlier run is restored at launch.
        XCTAssertTrue(app.buttons["English"].waitForExistence(timeout: 10))
        app.buttons["English"].tap()

        XCTAssertTrue(app.staticTexts["Mar 29, 2026, 4:30\(nnbsp)PM"].waitForExistence(timeout: 10), "Tokyo")
        XCTAssertTrue(app.staticTexts["Mar 29, 2026, 3:30\(nnbsp)AM"].exists, "New York")
        XCTAssertTrue(app.staticTexts["UTC+5:30 · same day"].exists, "Kolkata")
        XCTAssertTrue(app.staticTexts["Sunday, March 29, 2026 at 9:30\(nnbsp)AM in Berlin"].exists)
        XCTAssertTrue(app.staticTexts["Berlin to Tokyo: 8,918.4 km"].exists)

        // Seven hours earlier crosses the clock change: 01:30 in winter time, the evening before in New York.
        for _ in 0..<7 { app.buttons["1 hour earlier"].tap() }
        XCTAssertTrue(app.staticTexts["Mar 29, 2026, 1:30\(nnbsp)AM"].waitForExistence(timeout: 5), "Berlin")
        XCTAssertTrue(app.staticTexts["UTC+1 · same day"].exists)
        XCTAssertTrue(app.staticTexts["Mar 28, 2026, 8:30\(nnbsp)PM"].exists, "New York")
        XCTAssertTrue(app.staticTexts["UTC−4 · previous day"].exists)
        for _ in 0..<7 { app.buttons["1 hour later"].tap() }

        app.buttons["Deutsch"].tap()
        XCTAssertTrue(app.staticTexts["Tokio"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["29.03.2026, 16:30"].exists, "Tokyo in German")
        XCTAssertTrue(app.staticTexts["Sonntag, 29. März 2026 um 09:30 in Berlin"].exists)
        XCTAssertTrue(app.staticTexts["Berlin–Tokio: 8.918,4 km"].exists)
        XCTAssertTrue(app.buttons["1 Stunde später"].exists)

        // The system's formatters: German words, the region's settings (en_US: 12-hour clock, "8,918.4").
        let label = { (s: String) in app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", s)).firstMatch }
        XCTAssertTrue(label("Sonntag, 29. März 2026 um 9:30").waitForExistence(timeout: 5))
        XCTAssertTrue(label("12-Stunden-Format").exists)
        XCTAssertTrue(app.staticTexts["Berlin–Tokio: 8,918.4 km"].exists)

        app.buttons["Русский"].tap()
        XCTAssertTrue(app.staticTexts["Токио"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["29 мар. 2026\(nnbsp)г., 16:30"].exists)
        XCTAssertTrue(app.staticTexts["Берлин — Токио: 8\u{A0}918,4 км"].exists)

        app.buttons["English"].tap()
        XCTAssertTrue(app.staticTexts["Tokyo"].waitForExistence(timeout: 5))
    }

    /// The user turned on 24-hour time: the system formats follow it, the app's own (ICU4X) formats keep
    /// the language's clock.
    @MainActor
    func testSystemFormatsFollowThe24HourSetting() throws {
        let app = XCUIApplication()
        app.launchArguments = ["-rn-screen", "meeting", "-AppleLanguages", "(en-US)", "-AppleLocale", "en_US@hours=h23"]
        app.launch()
        XCTAssertTrue(app.buttons["English"].waitForExistence(timeout: 10))
        app.buttons["English"].tap()
        XCTAssertTrue(app.staticTexts["Mar 29, 2026, 4:30\(nnbsp)PM"].waitForExistence(timeout: 10), "Tokyo, ICU4X")
        let label = { (s: String) in app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", s)).firstMatch }
        XCTAssertTrue(label("24-hour clock").waitForExistence(timeout: 5))
        XCTAssertTrue(label("Sunday, March 29, 2026 at 09:30").exists, "system format")
        // Another app language keeps the user's clock.
        app.buttons["Deutsch"].tap()
        XCTAssertTrue(label("24-Stunden-Format").waitForExistence(timeout: 5))
        XCTAssertTrue(label("Sonntag, 29. März 2026 um 09:30").exists, "system format in German")
        app.buttons["English"].tap()
    }
}
