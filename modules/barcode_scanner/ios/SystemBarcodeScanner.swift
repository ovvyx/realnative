// Adapter: BarcodeScanner contract → AVCaptureDevice's camera permission, codes from the
// `barcode_camera` view (BarcodeCamera.swift, AVCaptureMetadataOutput) and Vision for image files.
// No logic: codes are passed on as read, once per appearance.
import AVFoundation
import UIKit
import Vision

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makeBarcodeScanner() -> any BarcodeScanner { SystemBarcodeScanner() }

public final class SystemBarcodeScanner: BarcodeScanner, @unchecked Sendable {
    public init() {}

    public func requestCamera() async throws -> Bool {
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized:
            BarcodeScans.shared.setAllowed(true)
            return true
        case .notDetermined:
            let granted = await AVCaptureDevice.requestAccess(for: .video)
            BarcodeScans.shared.setAllowed(granted)
            return granted
        default:
            return false
        }
    }

    public func nextScan() async throws -> Barcode {
        await BarcodeScans.shared.next()
    }

    public func scanImage(path: String) async throws -> [Barcode] {
        let url = URL(fileURLWithPath: path)
        guard FileManager.default.fileExists(atPath: path) else {
            throw BarcodeScannerError.Platform(detail: "no file at \(path)")
        }
        let request = VNDetectBarcodesRequest()
        let handler = VNImageRequestHandler(url: url)
        do {
            try handler.perform([request])
        } catch {
            throw BarcodeScannerError.Platform(detail: error.localizedDescription)
        }
        // Vision's coordinates start at the bottom: the highest code first.
        return (request.results ?? [])
            .sorted { $0.boundingBox.maxY > $1.boundingBox.maxY }
            .compactMap { o in
                guard let text = o.payloadStringValue, !text.isEmpty else { return nil }
                return Barcode(format: BarcodeScans.format(o.symbology), text: text)
            }
    }
}

/// Codes read by the camera view on their way to `next_scan`, and the camera permission the view
/// waits for. Shared by the adapter and the view (one camera on screen at a time).
public final class BarcodeScans: @unchecked Sendable {
    public static let shared = BarcodeScans()
    private let lock = NSLock()
    private var waiting: [CheckedContinuation<Barcode, Never>] = []
    private var queued: Barcode?
    private var last: String?
    private var lastSeen = Date.distantPast
    /// Read again after a code was out of view this long.
    private let againAfter: TimeInterval = 2

    @MainActor public private(set) var allowed = AVCaptureDevice.authorizationStatus(for: .video) == .authorized
    @MainActor var onAllowed: [() -> Void] = []

    func setAllowed(_ value: Bool) {
        Task { @MainActor in
            allowed = value
            onAllowed.forEach { $0() }
        }
    }

    func next() async -> Barcode {
        await withCheckedContinuation { cont in
            lock.withLock {
                if let q = queued {
                    queued = nil
                    cont.resume(returning: q)
                } else {
                    waiting.append(cont)
                }
            }
        }
    }

    /// The camera starts: nothing from an earlier session is reported, a code in view is new.
    func clear() {
        lock.withLock {
            queued = nil
            last = nil
        }
    }

    /// Called by the camera view with the codes of a frame.
    func offer(_ barcode: Barcode) {
        let now = Date()
        let cont: CheckedContinuation<Barcode, Never>? = lock.withLock {
            // The same code still in view: not again until it was gone for a while.
            if barcode.text == last, now.timeIntervalSince(lastSeen) < againAfter {
                lastSeen = now
                return nil
            }
            last = barcode.text
            lastSeen = now
            if waiting.isEmpty {
                queued = barcode
                return nil
            }
            return waiting.removeFirst()
        }
        cont?.resume(returning: barcode)
    }

    /// The camera's symbologies: every common 1D and 2D one the device supports.
    static let types: [AVMetadataObject.ObjectType] = [
        .qr, .microQR, .dataMatrix, .aztec, .pdf417, .microPDF417, .ean8, .ean13, .upce, .code39,
        .code39Mod43, .code93, .code128, .itf14, .interleaved2of5, .codabar, .gs1DataBar,
        .gs1DataBarExpanded, .gs1DataBarLimited,
    ]

    static func format(_ t: AVMetadataObject.ObjectType) -> BarcodeFormat {
        switch t {
        case .qr: .qr
        case .microQR: .microQr
        case .dataMatrix: .dataMatrix
        case .aztec: .aztec
        case .pdf417, .microPDF417: .pdf417
        case .ean8: .ean8
        case .ean13: .ean13
        case .upce: .upcE
        case .code39, .code39Mod43: .code39
        case .code93: .code93
        case .code128: .code128
        case .itf14, .interleaved2of5: .itf
        case .codabar: .codabar
        case .gs1DataBar: .dataBar
        case .gs1DataBarExpanded: .dataBarExpanded
        case .gs1DataBarLimited: .dataBarLimited
        default: .other
        }
    }

    static func format(_ s: VNBarcodeSymbology) -> BarcodeFormat {
        switch s {
        case .qr: .qr
        case .microQR: .microQr
        case .dataMatrix: .dataMatrix
        case .aztec: .aztec
        case .pdf417, .microPDF417: .pdf417
        case .ean8: .ean8
        case .ean13: .ean13
        case .upce: .upcE
        case .code39, .code39Checksum, .code39FullASCII, .code39FullASCIIChecksum: .code39
        case .code93, .code93i: .code93
        case .code128: .code128
        case .itf14, .i2of5, .i2of5Checksum: .itf
        case .codabar: .codabar
        case .gs1DataBar: .dataBar
        case .gs1DataBarExpanded: .dataBarExpanded
        case .gs1DataBarLimited: .dataBarLimited
        default: .other
        }
    }
}
