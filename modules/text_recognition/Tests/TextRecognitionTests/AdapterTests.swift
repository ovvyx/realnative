import XCTest
import UIKit
import AppLogic
@testable import TextRecognition

final class AdapterTests: XCTestCase {
    private func makeImage(_ text: String) throws -> String {
        let size = CGSize(width: 900, height: 300)
        let image = UIGraphicsImageRenderer(size: size).image { ctx in
            UIColor.white.setFill()
            ctx.fill(CGRect(origin: .zero, size: size))
            (text as NSString).draw(at: CGPoint(x: 40, y: 100),
                                    withAttributes: [.font: UIFont.systemFont(ofSize: 72, weight: .bold), .foregroundColor: UIColor.black])
        }
        let path = NSTemporaryDirectory() + "ocr-\(UUID().uuidString).png"
        try XCTUnwrap(image.pngData()).write(to: URL(fileURLWithPath: path))
        return path
    }

    func testRecognizesRenderedText() async throws {
        let lines = try await VisionTextRecognizer().recognize(imagePath: try makeImage("Hello Rust World"))
        XCTAssertEqual(lines.joined(separator: " ").lowercased(), "hello rust world")
    }

    func testMissingFileIsATypedError() async throws {
        do {
            _ = try await VisionTextRecognizer().recognize(imagePath: "/nonexistent.png")
            XCTFail("expected an error")
        } catch let TextRecognitionError.Platform(detail) {
            XCTAssertTrue(detail.contains("no file"), detail)
        }
    }
}
