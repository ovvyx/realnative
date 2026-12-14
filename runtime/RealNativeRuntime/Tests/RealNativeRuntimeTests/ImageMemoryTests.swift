import UIKit
import XCTest
@testable import RealNativeRuntime

/// A decoded image still shown survives the cache being emptied (as on going to the background).
final class ImageMemoryTests: XCTestCase {
    private func entry() -> RNImageMemory.Entry {
        let image = UIGraphicsImageRenderer(size: CGSize(width: 4, height: 4)).image { _ in }
        return RNImageMemory.Entry(image, whole: true)
    }

    func testShownImageOutlivesEviction() {
        let url = URL(string: "https://example.com/shown.png")!
        autoreleasepool {
            let held = entry()
            RNImageMemory.set(url, held)
            RNImageMemory.cache.removeAllObjects()
            XCTAssertTrue(RNImageMemory.get(url) === held, "still held by a view: found")
            // Back in the cache: a second eviction while held finds it again.
            RNImageMemory.cache.removeAllObjects()
            XCTAssertTrue(RNImageMemory.get(url) === held)
        }
        RNImageMemory.cache.removeAllObjects()
        XCTAssertNil(RNImageMemory.get(url), "no longer shown: gone with the cache")
    }
}
