// Adapter tests (simulator): the copy step that turns a picked item into a readable file path.
// The picker UI itself is covered by the app's UI test.
import AppLogic
import UIKit
import XCTest
@testable import PhotoPickerUI

final class AdapterTests: XCTestCase {
    private func copy(_ provider: NSItemProvider) async throws -> String {
        try await withCheckedThrowingContinuation { cont in
            SystemPhotoPicker.copyImage(from: provider) { cont.resume(with: $0) }
        }
    }

    func testCopiesPickedImageToTemporaryFile() async throws {
        let source = FileManager.default.temporaryDirectory.appendingPathComponent("source-\(UUID().uuidString).png")
        let image = UIGraphicsImageRenderer(size: CGSize(width: 8, height: 8)).image { ctx in
            UIColor.red.setFill()
            ctx.fill(CGRect(x: 0, y: 0, width: 8, height: 8))
        }
        try XCTUnwrap(image.pngData()).write(to: source)
        let provider = try XCTUnwrap(NSItemProvider(contentsOf: source))

        let path = try await copy(provider)

        XCTAssertNotEqual(path, source.path)
        XCTAssertTrue(path.hasPrefix(FileManager.default.temporaryDirectory.path))
        XCTAssertNotNil(UIImage(contentsOfFile: path))
    }

    func testRejectsNonImageItems() async throws {
        let provider = NSItemProvider(object: "not an image" as NSString)
        do {
            _ = try await copy(provider)
            XCTFail("expected an error")
        } catch let PhotoPickerError.Platform(detail) {
            XCTAssertTrue(detail.contains("not an image"))
        }
    }
}
