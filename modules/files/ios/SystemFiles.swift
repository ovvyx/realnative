// Adapter: Files contract → UIDocumentPickerViewController (open as copies, export), the share sheet
// (UIActivityViewController) and Quick Look (QLPreviewController). No logic.
import QuickLook
import UIKit
import UniformTypeIdentifiers

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makeFiles() -> any Files { SystemFiles() }

@MainActor
public final class SystemFiles: NSObject, Files, UIDocumentPickerDelegate, QLPreviewControllerDataSource,
    QLPreviewControllerDelegate {
    private var picking: CheckedContinuation<[URL], Never>?
    private var preview: (url: URL, done: CheckedContinuation<Void, Never>)?

    override public init() { super.init() }

    // MARK: pick

    public func pick(options: PickOptions) async throws -> [PickedFile] {
        guard picking == nil, preview == nil else { throw FilesError.Platform(detail: "a file screen is already open") }
        let presenter = try Self.presenter()
        let types = options.types.isEmpty ? [UTType.item] : options.types.map(Self.type(ofMime:))
        let urls = await withCheckedContinuation { cont in
            picking = cont
            let picker = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: true)
            picker.allowsMultipleSelection = options.multiple
            picker.delegate = self
            presenter.present(picker, animated: true)
        }
        return try urls.map(Self.keep)
    }

    /// "image/*" → public.image; "text/plain" → public.plain-text; unknown → any item.
    private static func type(ofMime mime: String) -> UTType {
        if mime == "*/*" { return .item }
        if mime.hasSuffix("/*") {
            switch mime.dropLast(2) {
            case "image": return .image
            case "video": return .movie
            case "audio": return .audio
            case "text": return .text
            default: return .item
            }
        }
        return UTType(mimeType: mime) ?? .item
    }

    /// Moves a picked copy (the picker's Inbox) to tmp/picked/<uuid>/<name>.
    private static func keep(_ url: URL) throws -> PickedFile {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("picked", isDirectory: true)
            .appendingPathComponent(UUID().uuidString, isDirectory: true)
        do {
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            let dest = dir.appendingPathComponent(url.lastPathComponent)
            try FileManager.default.moveItem(at: url, to: dest)
            let size = (try? dest.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
            let mime = UTType(filenameExtension: dest.pathExtension)?.preferredMIMEType
            return PickedFile(path: dest.path, name: url.lastPathComponent, size: UInt64(size), mimeType: mime)
        } catch {
            throw FilesError.Platform(detail: error.localizedDescription)
        }
    }

    public func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        finishPicking(urls)
    }

    public func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        finishPicking([])
    }

    private func finishPicking(_ urls: [URL]) {
        let p = picking
        picking = nil
        p?.resume(returning: urls)
    }

    // MARK: save

    public func save(path: String, name: String, mimeType: String) async throws -> Bool {
        guard picking == nil, preview == nil else { throw FilesError.Platform(detail: "a file screen is already open") }
        let source = URL(fileURLWithPath: path)
        guard FileManager.default.fileExists(atPath: path) else { throw FilesError.NotFound(path: path) }
        let presenter = try Self.presenter()
        // The exported copy takes the name of the file handed over: copy it under `name` first.
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("export", isDirectory: true)
            .appendingPathComponent(UUID().uuidString, isDirectory: true)
        let named = dir.appendingPathComponent(name)
        do {
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            try FileManager.default.copyItem(at: source, to: named)
        } catch {
            throw FilesError.Platform(detail: error.localizedDescription)
        }
        defer { try? FileManager.default.removeItem(at: dir) }
        let urls = await withCheckedContinuation { cont in
            picking = cont
            let picker = UIDocumentPickerViewController(forExporting: [named], asCopy: true)
            picker.delegate = self
            presenter.present(picker, animated: true)
        }
        return !urls.isEmpty
    }

    // MARK: share

    public func share(content: ShareContent) async throws -> ShareResult {
        var items: [Any] = []
        if let text = content.text { items.append(text) }
        if let url = content.url, let u = URL(string: url) { items.append(u) }
        for path in content.files {
            guard FileManager.default.fileExists(atPath: path) else { throw FilesError.NotFound(path: path) }
            items.append(URL(fileURLWithPath: path))
        }
        guard !items.isEmpty else { throw FilesError.Platform(detail: "nothing to share") }
        let presenter = try Self.presenter()
        let sheet = UIActivityViewController(activityItems: items, applicationActivities: nil)
        if let subject = content.subject { sheet.setValue(subject, forKey: "subject") }
        // iPad: the sheet is a popover; anchor it at the middle of the screen.
        if let pop = sheet.popoverPresentationController {
            pop.sourceView = presenter.view
            pop.sourceRect = CGRect(x: presenter.view.bounds.midX, y: presenter.view.bounds.midY, width: 0, height: 0)
            pop.permittedArrowDirections = []
        }
        return await withCheckedContinuation { cont in
            sheet.completionWithItemsHandler = { type, completed, _, _ in
                cont.resume(returning: ShareResult(completed: completed, target: completed ? type?.rawValue : nil))
            }
            presenter.present(sheet, animated: true)
        }
    }

    // MARK: open

    public func openFile(path: String, mimeType: String) async throws {
        guard picking == nil, preview == nil else { throw FilesError.Platform(detail: "a file screen is already open") }
        let url = URL(fileURLWithPath: path)
        guard FileManager.default.fileExists(atPath: path) else { throw FilesError.NotFound(path: path) }
        guard QLPreviewController.canPreview(url as NSURL) else { throw FilesError.NoApp }
        let presenter = try Self.presenter()
        await withCheckedContinuation { cont in
            preview = (url, cont)
            let ql = QLPreviewController()
            ql.dataSource = self
            ql.delegate = self
            presenter.present(ql, animated: true)
        }
    }

    public nonisolated func numberOfPreviewItems(in controller: QLPreviewController) -> Int { 1 }

    public nonisolated func previewController(_ controller: QLPreviewController, previewItemAt index: Int) -> any QLPreviewItem {
        MainActor.assumeIsolated { (preview?.url ?? URL(fileURLWithPath: "/")) as NSURL }
    }

    public nonisolated func previewControllerDidDismiss(_ controller: QLPreviewController) {
        MainActor.assumeIsolated {
            let p = preview
            preview = nil
            p?.done.resume()
        }
    }

    // MARK: presenting

    private static func presenter() throws -> UIViewController {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let scene = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
        var top = scene?.keyWindow?.rootViewController
        while let next = top?.presentedViewController { top = next }
        guard let top else { throw FilesError.Platform(detail: "no visible window") }
        return top
    }
}
