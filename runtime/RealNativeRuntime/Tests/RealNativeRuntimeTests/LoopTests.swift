import XCTest
@testable import RealNativeRuntime

/// Same values as LoopTest.kt: both platforms draw repeating effects from one formula.
final class LoopTests: XCTestCase {
    func testPulse() {
        XCTAssertEqual(RNLoop.pulse(0, scale: 1.2, half: 800), 1, accuracy: 1e-9)
        XCTAssertEqual(RNLoop.pulse(800, scale: 1.2, half: 800), 1.2, accuracy: 1e-9)
        XCTAssertEqual(RNLoop.pulse(400, scale: 1.2, half: 800), 1.1, accuracy: 1e-9)
        XCTAssertEqual(RNLoop.pulse(1600, scale: 1.2, half: 800), 1, accuracy: 1e-9)
    }
}
