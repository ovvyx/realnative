// Adapter: PhotoPicker contract → PHPickerViewController (out of process: no photo library
// permission) and UIImagePickerController's camera (the app's Info.plist needs
// NSCameraUsageDescription). No logic: returns a file path or nil.
import PhotosUI
import UIKit
import UniformTypeIdentifiers

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makePhotoPicker() -> any PhotoPicker { SystemPhotoPicker() }

@MainActor
public final class SystemPhotoPicker: NSObject, PhotoPicker, PHPickerViewControllerDelegate,
    UIImagePickerControllerDelegate, UINavigationControllerDelegate {
    private var pending: CheckedContinuation<String?, Error>?
    private var pendingPhoto: CheckedContinuation<String?, Error>?

    override public init() { super.init() }

    public func pickImage() async throws -> String? {
        guard pending == nil else {
            throw PhotoPickerError.Platform(detail: "a photo picker is already open")
        }
        guard let presenter = Self.topViewController() else {
            throw PhotoPickerError.Platform(detail: "no visible window to present the photo picker")
        }
        return try await withCheckedThrowingContinuation { cont in
            pending = cont
            var config = PHPickerConfiguration()
            config.filter = .images
            config.selectionLimit = 1
            let picker = PHPickerViewController(configuration: config)
            picker.delegate = self
            presenter.present(picker, animated: true)
        }
    }

    public func takePhoto() async throws -> String? {
        guard pendingPhoto == nil else {
            throw PhotoPickerError.Platform(detail: "the camera is already open")
        }
        guard UIImagePickerController.isSourceTypeAvailable(.camera) else {
            throw PhotoPickerError.Platform(detail: "this device has no camera")
        }
        guard let presenter = Self.topViewController() else {
            throw PhotoPickerError.Platform(detail: "no visible window to open the camera")
        }
        return try await withCheckedThrowingContinuation { cont in
            pendingPhoto = cont
            let camera = UIImagePickerController()
            camera.sourceType = .camera
            camera.delegate = self
            presenter.present(camera, animated: true)
        }
    }

    public func imagePickerController(
        _ picker: UIImagePickerController,
        didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
    ) {
        picker.dismiss(animated: true)
        guard let cont = pendingPhoto else { return }
        pendingPhoto = nil
        guard let image = info[.originalImage] as? UIImage, let data = image.jpegData(compressionQuality: 0.8) else {
            cont.resume(throwing: PhotoPickerError.Platform(detail: "the camera returned no photo"))
            return
        }
        let dest = FileManager.default.temporaryDirectory.appendingPathComponent("photo-\(UUID().uuidString).jpg")
        do {
            try data.write(to: dest)
            cont.resume(returning: dest.path)
        } catch {
            cont.resume(throwing: PhotoPickerError.Platform(detail: error.localizedDescription))
        }
    }

    public func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
        picker.dismiss(animated: true)
        pendingPhoto?.resume(returning: nil)
        pendingPhoto = nil
    }

    public func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        picker.dismiss(animated: true)
        guard let cont = pending else { return }
        pending = nil
        guard let provider = results.first?.itemProvider else {
            cont.resume(returning: nil)
            return
        }
        Self.copyImage(from: provider) { result in cont.resume(with: result.map { Optional($0) }) }
    }

    /// Copies the picked image into the temporary directory (the provider's file is deleted after the callback).
    nonisolated static func copyImage(
        from provider: NSItemProvider,
        completion: @escaping @Sendable (Result<String, Error>) -> Void
    ) {
        let type = UTType.image.identifier
        guard provider.hasItemConformingToTypeIdentifier(type) else {
            completion(.failure(PhotoPickerError.Platform(detail: "the picked item is not an image")))
            return
        }
        provider.loadFileRepresentation(forTypeIdentifier: type) { url, error in
            guard let url else {
                completion(.failure(PhotoPickerError.Platform(detail: error?.localizedDescription ?? "no file")))
                return
            }
            let ext = url.pathExtension.isEmpty ? "img" : url.pathExtension
            let dest = FileManager.default.temporaryDirectory
                .appendingPathComponent("picked-\(UUID().uuidString).\(ext)")
            do {
                try FileManager.default.copyItem(at: url, to: dest)
                completion(.success(dest.path))
            } catch {
                completion(.failure(PhotoPickerError.Platform(detail: error.localizedDescription)))
            }
        }
    }

    private static func topViewController() -> UIViewController? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let scene = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
        var top = scene?.keyWindow?.rootViewController
        while let next = top?.presentedViewController { top = next }
        return top
    }
}
