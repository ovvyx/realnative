import ImageIO
import SwiftUI

public enum RNResize: Sendable { case cover, contain, stretch }

/// Images. Bundled assets come from the app's asset catalog (PNG at 3x: points = pixels /
/// 3, as dp on Android); remote ones load through `URLCache.shared` (enlarged by
/// `RNImageCache.install()`), are decoded at the size they are shown (as Coil does on Android) and stay
/// decoded in memory, so an image already shown appears in the first frame of a new view. Decorative
/// unless an accessibility label is set.
public struct RNImage: View {
    enum Source { case asset(String, Bundle), url(URL?) }
    let source: Source
    let resize: RNResize
    let tint: UInt32?
    /// The box the image fills (remote images are decoded for it).
    @State private var box: CGSize = .zero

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
        switch source {
        case let .asset(name, bundle):
            Color.clear
                .overlay { fitted(Image(name, bundle: bundle)) }
                .clipped()
                .accessibilityHidden(true)
        case let .url(url):
            Color.clear
                .onGeometryChange(for: CGSize.self) { $0.size } action: { box = $0 }
                .overlay {
                    RNRemoteImage(url: url, box: box) { image in
                        if let image { fitted(image) } else { RNColor.disabled }
                    }
                }
                .clipped()
                .accessibilityHidden(true)
        }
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

/// Decoded remote images, by URL (evicted under memory pressure): the largest decoded so far, and
/// whether it is the whole image.
enum RNImageMemory {
    final class Entry: @unchecked Sendable {  // immutable: a decoded image and a flag
        let image: UIImage
        let whole: Bool
        init(_ image: UIImage, whole: Bool) { self.image = image; self.whole = whole }

        /// Enough pixels to fill a box of `px` pixels (cover), within a pixel.
        func fills(_ px: CGSize) -> Bool {
            whole || (CGFloat(image.cgImage?.width ?? 0) + 1 >= px.width && CGFloat(image.cgImage?.height ?? 0) + 1 >= px.height)
        }
    }

    nonisolated(unsafe) static let cache: NSCache<NSURL, Entry> = {
        let c = NSCache<NSURL, Entry>()
        c.totalCostLimit = 100 << 20
        return c
    }()
    /// The same entries, held weakly: `NSCache` is emptied when the app goes to the background or
    /// memory runs low, while the views on screen still hold their images. Without this, every image
    /// on screen would blink to its placeholder and load again on return.
    nonisolated(unsafe) static let alive = NSMapTable<NSURL, Entry>.strongToWeakObjects()
    static let lock = NSLock()

    static func get(_ url: URL) -> Entry? {
        if let entry = cache.object(forKey: url as NSURL) { return entry }
        lock.lock()
        let entry = alive.object(forKey: url as NSURL)
        lock.unlock()
        if let entry { cache.setObject(entry, forKey: url as NSURL, cost: cost(entry)) }
        return entry
    }
    static func set(_ url: URL, _ entry: Entry) {
        cache.setObject(entry, forKey: url as NSURL, cost: cost(entry))
        lock.lock()
        alive.setObject(entry, forKey: url as NSURL)
        lock.unlock()
    }
    private static func cost(_ entry: Entry) -> Int {
        (entry.image.cgImage?.width ?? 0) * (entry.image.cgImage?.height ?? 0) * 4
    }

    /// Decodes `data` with enough pixels to cover a box of `px` pixels (never more than the image
    /// has), off the main thread's budget: ImageIO scales while decoding, so a large photo shown small
    /// takes the memory of the small one.
    static func decode(_ data: Data, px: CGSize) -> Entry? {
        let noCache = [kCGImageSourceShouldCache: false] as CFDictionary
        guard let src = CGImageSourceCreateWithData(data as CFData, noCache),
              let props = CGImageSourceCopyPropertiesAtIndex(src, 0, nil) as? [CFString: Any],
              var w = (props[kCGImagePropertyPixelWidth] as? NSNumber)?.doubleValue,
              var h = (props[kCGImagePropertyPixelHeight] as? NSNumber)?.doubleValue, w > 0, h > 0
        else { return UIImage(data: data)?.preparingForDisplay().map { Entry($0, whole: true) } }
        // EXIF orientations 5–8 turn the image a quarter.
        if let o = (props[kCGImagePropertyOrientation] as? NSNumber)?.intValue, o >= 5 { swap(&w, &h) }
        let s = max(px.width / w, px.height / h)
        if s >= 1 || px.width <= 0 || px.height <= 0 {
            return UIImage(data: data)?.preparingForDisplay().map { Entry($0, whole: true) }
        }
        let options = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceThumbnailMaxPixelSize: Int((max(w, h) * s).rounded(.up)),
        ] as CFDictionary
        guard let cg = CGImageSourceCreateThumbnailAtIndex(src, 0, options) else { return nil }
        return Entry(UIImage(cgImage: cg), whole: false)
    }
}

/// A remote image: from memory at once when it was decoded before (large enough for its box),
/// otherwise loaded (HTTP cache) and decoded for the box off the main thread.
struct RNRemoteImage<Content: View>: View {
    let url: URL?
    /// The box in points; nothing loads until it is known.
    let box: CGSize
    @ViewBuilder let content: (Image?) -> Content
    @State private var loaded: (url: URL, entry: RNImageMemory.Entry)?
    @Environment(\.displayScale) private var scale

    /// The box in pixels, rounded up to 32 so small size changes do not decode again.
    private var px: CGSize {
        func up(_ v: CGFloat) -> CGFloat { (v * scale / 32).rounded(.up) * 32 }
        return CGSize(width: up(box.width), height: up(box.height))
    }

    var body: some View {
        // `loaded` is read on every pass: SwiftUI redraws only for state the body read, and a sharper
        // decode replacing a smaller cached one (a thumbnail of the same URL) must redraw.
        let current = loaded
        let entry = url.flatMap { u in RNImageMemory.get(u) ?? (current?.url == u ? current?.entry : nil) }
        content(entry.map { Image(uiImage: $0.image) })
            .task(id: Key(url: url, px: px)) {
                let px = px
                guard let url, px.width > 0, px.height > 0 else { return }
                if let cached = RNImageMemory.get(url), cached.fills(px) {
                    // Held by the view, so it outlives the cache's eviction while it is shown.
                    if loaded?.entry !== cached { loaded = (url, cached) }
                    return
                }
                guard let (data, _) = try? await URLSession.shared.data(from: url) else { return }
                let decoded = await Task.detached(priority: .userInitiated) { RNImageMemory.decode(data, px: px) }.value
                guard let decoded, !Task.isCancelled else { return }
                // Keep the larger of what is cached and what was decoded.
                if let cached = RNImageMemory.get(url), cached.whole || (cached.image.cgImage?.width ?? 0) > (decoded.image.cgImage?.width ?? 0) {
                    loaded = (url, cached)
                    return
                }
                RNImageMemory.set(url, decoded)
                loaded = (url, decoded)
            }
    }

    private struct Key: Equatable {
        let url: URL?
        let px: CGSize
    }
}
