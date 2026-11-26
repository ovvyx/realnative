import XCTest
import AppLogic
@testable import Storage

final class AdapterTests: XCTestCase {
    func testDirectoriesExistAndAreWritable() throws {
        let p = FileManagerAppPaths()
        for d in [p.dataDir(), p.cacheDir()] {
            XCTAssertTrue(FileManager.default.isWritableFile(atPath: d), d)
        }
    }

    /// A package test bundle has no host app, so the simulator denies Keychain access (-34018,
    /// missing entitlement); the round trip is then verified through the app's UI tests.
    func testKeychainRoundTrip() throws {
        let s = KeychainSecureStorage(service: "dev.realnative.test.\(UUID().uuidString)")
        do { _ = try s.get(key: "probe") } catch StorageError.Platform(let d) where d.contains("-34018") {
            throw XCTSkip("no Keychain entitlement without a host app")
        }
        XCTAssertNil(try s.get(key: "token"))
        try s.set(key: "token", value: "secret-1")
        XCTAssertEqual(try s.get(key: "token"), "secret-1")
        try s.set(key: "token", value: "secret-2")
        XCTAssertEqual(try s.get(key: "token"), "secret-2")
        try s.delete(key: "token")
        XCTAssertNil(try s.get(key: "token"))
    }
}
