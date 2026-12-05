import XCTest

/// The `maps` module on a live map (Google Maps when the iOS key is set, else Apple Maps): a long
/// press saves a place and opens its card, the list shows it, the map type switches. Twin:
/// PlacesUiTest (Android).
final class PlacesUITests: XCTestCase {
    @MainActor
    func testLongPressSavesAPlaceOnGoogleMaps() throws { try longPressSavesAPlace(provider: "google") }

    @MainActor
    func testLongPressSavesAPlaceOnAppleMaps() throws { try longPressSavesAPlace(provider: "apple") }

    @MainActor
    private func longPressSavesAPlace(provider: String) throws {
        let app = XCUIApplication()
        app.launchArguments = ["-AppleLanguages", "(en)"]
        app.launchEnvironment["PLACES_MAP_PROVIDER"] = provider
        app.launch()
        XCTAssertTrue(app.buttons["My location"].waitForExistence(timeout: 15))
        // The map type button names the next type.
        app.buttons["Satellite"].tap()
        XCTAssertTrue(app.buttons["Hybrid"].waitForExistence(timeout: 5))
        app.buttons["Hybrid"].tap()
        app.buttons["Terrain"].tap()
        XCTAssertTrue(app.buttons["Standard"].waitForExistence(timeout: 5))
        app.buttons["Standard"].tap()
        // A long press in the middle of the map: the place's card.
        app.windows.firstMatch.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).press(forDuration: 1.2)
        XCTAssertTrue(app.buttons["Remove place"].waitForExistence(timeout: 15))
        app.buttons["Places"].tap()
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label CONTAINS ','")).firstMatch.waitForExistence(timeout: 5))
        // Back on the map, the place is removed again.
        app.buttons["Map"].tap()
        app.buttons["Remove place"].tap()
        XCTAssertFalse(app.buttons["Remove place"].waitForExistence(timeout: 2))
    }
}
