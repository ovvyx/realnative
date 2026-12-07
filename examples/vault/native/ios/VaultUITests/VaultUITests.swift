import Darwin
import XCTest

/// The `biometrics` module against the simulator's biometrics: unlock, a note stored as a secret that
/// opens after another prompt, a signing key whose signature app logic verifies. The simulator's
/// enrollment and finger/face matches are driven by the notifications its BiometricKit listens to.
/// Twin: VaultUiTest (Android).
final class VaultUITests: XCTestCase {
    // libnotify (in libSystem; its header is not part of the iOS SDK's Swift modules).
    private typealias Post = @convention(c) (UnsafePointer<CChar>) -> UInt32
    private typealias Check = @convention(c) (UnsafePointer<CChar>, UnsafeMutablePointer<Int32>) -> UInt32
    private typealias SetState = @convention(c) (Int32, UInt64) -> UInt32
    private func sym<T>(_ name: String, _: T.Type) -> T { unsafeBitCast(dlsym(dlopen(nil, RTLD_NOW), name), to: T.self) }

    private func post(_ name: String) { _ = sym("notify_post", Post.self)(name) }

    private func enroll(_ on: Bool) {
        var token: Int32 = 0
        _ = sym("notify_register_check", Check.self)("com.apple.BiometricKit.enrollmentChanged", &token)
        _ = sym("notify_set_state", SetState.self)(token, on ? 1 : 0)
        post("com.apple.BiometricKit.enrollmentChanged")
    }

    /// Face ID asks once whether the app may use it (iOS 18: already when the app checks the status).
    private func allowFaceID() {
        let alert = XCUIApplication(bundleIdentifier: "com.apple.springboard").alerts
            .matching(NSPredicate(format: "label CONTAINS 'Face ID'")).firstMatch
        guard alert.waitForExistence(timeout: 3) else { return }
        for label in ["Allow", "OK"] where alert.buttons[label].exists {
            alert.buttons[label].tap()
            return
        }
    }

    /// The prompt is up: a matching finger (Touch ID) or face (Face ID).
    private func match() {
        allowFaceID()
        sleep(2)
        post("com.apple.BiometricKit_Sim.fingerTouch.match")
        post("com.apple.BiometricKit_Sim.pearl.match")
    }

    @MainActor
    func testUnlockNoteAndSignature() throws {
        enroll(true)
        let app = XCUIApplication()
        app.launchArguments = ["-AppleLanguages", "(en)"]
        app.launch()
        allowFaceID()

        let unlock = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Unlock with'")).firstMatch
        XCTAssertTrue(unlock.waitForExistence(timeout: 15))
        unlock.tap()
        match()
        XCTAssertTrue(app.buttons["Lock"].waitForExistence(timeout: 10), "\(app.staticTexts.allElementsBoundByIndex.map(\.label))")

        // A clean start: a note or key left by an earlier run.
        if app.buttons["Delete note"].exists { app.buttons["Delete note"].tap() }
        if app.buttons["Delete key"].exists { app.buttons["Delete key"].tap() }

        let field = app.textFields.firstMatch
        field.tap()
        field.typeText("Locker 1234")
        app.buttons["Save note"].tap()
        XCTAssertTrue(app.staticTexts["Note saved"].waitForExistence(timeout: 5))
        app.buttons["Open note"].tap()
        match()
        XCTAssertTrue(app.staticTexts["Locker 1234"].waitForExistence(timeout: 10))

        app.buttons["Create key"].tap()
        XCTAssertTrue(app.buttons["Sign in"].waitForExistence(timeout: 10), "\(app.staticTexts.allElementsBoundByIndex.map(\.label))")
        app.buttons["Sign in"].tap()
        match()
        XCTAssertTrue(app.staticTexts["Signature verified"].waitForExistence(timeout: 10))

        app.buttons["Delete key"].tap()
        XCTAssertTrue(app.buttons["Create key"].waitForExistence(timeout: 5))
        app.buttons["Delete note"].tap()
        XCTAssertFalse(app.buttons["Open note"].waitForExistence(timeout: 2))
        app.buttons["Lock"].tap()
        XCTAssertTrue(unlock.waitForExistence(timeout: 5))
    }
}
