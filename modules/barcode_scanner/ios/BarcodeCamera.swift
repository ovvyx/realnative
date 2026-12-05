// The `barcode_camera` view on iOS: the back camera through AVCaptureSession, codes read by
// AVCaptureMetadataOutput (the system's own reader). Found codes go to `BarcodeScans` (→ `next_scan`).
import AVFoundation
import SwiftUI
import UIKit

/// The back camera's picture, reading codes while `active`; `torch` turns the light on. Black
/// without the camera permission (it starts once the permission is given).
public struct BarcodeCamera: UIViewRepresentable {
    let active: Bool
    let torch: Bool

    public init(active: Bool, torch: Bool) {
        self.active = active
        self.torch = torch
    }

    public func makeUIView(context: Context) -> CameraView {
        let view = CameraView()
        BarcodeScans.shared.onAllowed.append { [weak view] in view?.update() }
        return view
    }

    public func updateUIView(_ view: CameraView, context: Context) {
        view.active = active
        view.torch = torch
        view.update()
    }

    public static func dismantleUIView(_ view: CameraView, coordinator: ()) {
        view.active = false
        view.update()
    }
}

public final class CameraView: UIView, AVCaptureMetadataOutputObjectsDelegate {
    override public class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }
    private var preview: AVCaptureVideoPreviewLayer { layer as! AVCaptureVideoPreviewLayer }

    var active = false
    var torch = false
    private var session: AVCaptureSession?
    private var device: AVCaptureDevice?
    /// Session work off the main thread (starting a session takes a moment).
    private let queue = DispatchQueue(label: "realnative.barcode-camera")

    init() {
        super.init(frame: .zero)
        backgroundColor = .black
        preview.videoGravity = .resizeAspectFill
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    @MainActor func update() {
        let run = active && BarcodeScans.shared.allowed && window != nil
        if run, session == nil {
            start()
        } else if !run, let s = session {
            session = nil
            device = nil
            queue.async { s.stopRunning() }
        }
        setTorch()
    }

    override public func didMoveToWindow() {
        super.didMoveToWindow()
        MainActor.assumeIsolated { update() }
    }

    @MainActor private func start() {
        guard let camera = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back),
              let input = try? AVCaptureDeviceInput(device: camera)
        else { return } // no camera (the simulator): stays black
        let s = AVCaptureSession()
        s.sessionPreset = .high
        guard s.canAddInput(input) else { return }
        s.addInput(input)
        let output = AVCaptureMetadataOutput()
        guard s.canAddOutput(output) else { return }
        s.addOutput(output)
        output.setMetadataObjectsDelegate(self, queue: queue)
        output.metadataObjectTypes = BarcodeScans.types.filter(output.availableMetadataObjectTypes.contains)
        preview.session = s
        session = s
        device = camera
        BarcodeScans.shared.clear()
        queue.async { [weak self] in
            s.startRunning()
            DispatchQueue.main.async { self?.setTorch() }
        }
    }

    @MainActor private func setTorch() {
        guard let d = device, d.hasTorch, (try? d.lockForConfiguration()) != nil else { return }
        d.torchMode = torch && session != nil ? .on : .off
        d.unlockForConfiguration()
    }

    public func metadataOutput(_ output: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject], from connection: AVCaptureConnection) {
        guard let code = objects.compactMap({ $0 as? AVMetadataMachineReadableCodeObject }).first,
              let text = code.stringValue, !text.isEmpty
        else { return }
        BarcodeScans.shared.offer(Barcode(format: BarcodeScans.format(code.type), text: text))
    }
}
