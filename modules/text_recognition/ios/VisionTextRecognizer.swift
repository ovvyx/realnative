// Adapter: TextRecognizer contract → Apple Vision. No logic: returns raw lines.
import Foundation
import Vision

public final class VisionTextRecognizer: TextRecognizer {
    public init() {}

    public func recognize(imagePath: String) async throws -> [String] {
        guard FileManager.default.fileExists(atPath: imagePath) else {
            throw TextRecognitionError.Platform(detail: "no file at \(imagePath)")
        }
        let url = URL(fileURLWithPath: imagePath)
        return try await withCheckedThrowingContinuation { cont in
            let request = VNRecognizeTextRequest { request, error in
                if let error {
                    cont.resume(throwing: TextRecognitionError.Platform(detail: error.localizedDescription))
                    return
                }
                let lines = (request.results as? [VNRecognizedTextObservation] ?? [])
                    .compactMap { $0.topCandidates(1).first?.string }
                cont.resume(returning: lines)
            }
            request.recognitionLevel = .accurate
            do {
                try VNImageRequestHandler(url: url).perform([request])
            } catch {
                cont.resume(throwing: TextRecognitionError.Platform(detail: error.localizedDescription))
            }
        }
    }
}
