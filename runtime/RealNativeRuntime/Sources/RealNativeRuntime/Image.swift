import SwiftUI

public enum RNResize: Sendable { case cover, contain, stretch }

/// Images. Bundled assets come from the app's asset catalog (PNG at 3x: points = pixels /
/// 3, as dp on Android); remote ones load through `URLCache.shared` (enlarged by
/// `RNImageCache.install()`) and stay decoded in memory, so an image already shown appears in the first
/// frame of a new view (as Coil's memory cache on Android). Decorative unless an accessibility label is set.
public struct RNImage: View {
    enum Source { case asset(String, Bundle), url(URL?) }
    let source: Source
    let resize: RNResize
    let tint: UInt32?

    public init(asset name: String, bundle: Bundle, resize: RNResize = .cover, tint: UInt32? = nil) {
        source = .asset(name, bundle)
        self.resize = resize
        self.tint = tint
    }

    public init(url: String, resize: RNResize = .cover, tint: UInt32? = nil) {
        source = .url(URL(string: url))
        self.resize = resize
        self.tint = tint
    }

    public var body: some View {
        Color.clear
            .overlay {
                switch source {
                case let .asset(name, bundle):
                    fitted(Image(name, bundle: bundle))
                case let .url(url):
                    RNRemoteImage(url: url) { image in
                        if let image { fitted(image) } else { RNColor.disabled }
                    }
                }
            }
            .clipped()
            .accessibilityHidden(true)
    }

    @ViewBuilder private func fitted(_ image: Image) -> some View {
        let i = image.resizable().renderingMode(tint == nil ? .original : .template)
        Group {
            switch resize {
            case .cover: i.aspectRatio(contentMode: .fill)
            case .contain: i.aspectRatio(contentMode: .fit)
            case .stretch: i
            }
        }
        .foregroundStyle(tint.map { Color(rgb: $0) } ?? RNColor.text)
    }
}

public enum RNImageCache {
    /// Remote images and other GET responses: 50 MB in memory, 300 MB on disk (HTTP caching rules).
    @MainActor public static func install() {
        URLCache.shared = URLCache(memoryCapacity: 50 << 20, diskCapacity: 300 << 20)
    }
}

/// Decoded remote images, by URL (evicted under memory pressure).
enum RNImageMemory {
    nonisolated(unsafe) static let cache: NSCache<NSURL, UIImage> = {
        let c = NSCache<NSURL, UIImage>()
        c.totalCostLimit = 100 << 20
        return c
    }()
    static func get(_ url: URL) -> UIImage? { cache.object(forKey: url as NSURL) }
    static func set(_ url: URL, _ image: UIImage) {
        let cost = Int(image.size.width * image.size.height * image.scale * image.scale * 4)
        cache.setObject(image, forKey: url as NSURL, cost: cost)
    }
}

/// A remote image: from memory at once when it was loaded before, otherwise loaded (HTTP cache) and
/// decoded off the main thread.
struct RNRemoteImage<Content: View>: View {
    let url: URL?
    @ViewBuilder let content: (Image?) -> Content
    @State private var loaded: (url: URL, image: UIImage)?

    var body: some View {
        let ui = url.flatMap { u in RNImageMemory.get(u) ?? (loaded?.url == u ? loaded?.image : nil) }
        content(ui.map { Image(uiImage: $0) })
            .task(id: url) {
                guard let url, RNImageMemory.get(url) == nil else { return }
                guard let (data, _) = try? await URLSession.shared.data(from: url) else { return }
                let image = await Task.detached { UIImage(data: data)?.preparingForDisplay() }.value
                guard let image, !Task.isCancelled else { return }
                RNImageMemory.set(url, image)
                loaded = (url, image)
            }
    }
}
