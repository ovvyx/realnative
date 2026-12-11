// Adapter: Pdf contract → PDFKit. App logic's options, page moves and searches reach the `pdf_view` on
// screen through `PdfHub`; its loading, page changes, zoom, taps and links go back as events. No logic:
// values in, events out.
import PDFKit
import SwiftUI
import UIKit

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makePdf() -> any Pdf { PdfKitAdapter() }

public final class PdfKitAdapter: Pdf, @unchecked Sendable {
    public init() {}

    public func nextEvent() async throws -> PdfEvent { await PdfHub.shared.nextEvent() }

    public func setOptions(view: String, options: PdfOptions) async throws {
        await MainActor.run { PdfHub.shared.state(view).options = options }
    }

    public func goToPage(view: String, page: UInt32, animated: Bool) async throws {
        await MainActor.run { PdfHub.shared.state(view).ask(.page(Int(page), animated)) }
    }

    public func setScale(view: String, scale: Double) async throws {
        await MainActor.run { PdfHub.shared.state(view).ask(.scale(scale)) }
    }

    public func search(view: String, text: String) async throws -> [SearchMatch] {
        try await MainActor.run {
            guard let v = PdfHub.shared.views[view] else { throw PdfError.Platform(detail: "view \(view) is not on screen") }
            return v.search(text)
        }
    }

    public func showMatch(view: String, index: UInt32) async throws {
        try await MainActor.run {
            guard let v = PdfHub.shared.views[view] else { throw PdfError.Platform(detail: "view \(view) is not on screen") }
            v.showMatch(Int(index))
        }
    }

    public func renderPage(path: String, page: UInt32, width: UInt32, password: String?) async throws -> String {
        let doc = try PdfKitDocument.open(path: path, password: password)
        guard page >= 1, let p = doc.page(at: Int(page) - 1) else {
            throw PdfError.Platform(detail: "no page \(page) (the document has \(doc.pageCount))")
        }
        let size = PdfKitDocument.size(of: p)
        let w = CGFloat(max(width, 1))
        // `thumbnail` takes points: one point per pixel here.
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        let image = UIGraphicsImageRenderer(size: CGSize(width: w, height: (w * size.height / max(size.width, 1)).rounded()), format: format).image { ctx in
            UIColor.white.setFill()
            ctx.fill(ctx.format.bounds)
            let thumb = p.thumbnail(of: ctx.format.bounds.size, for: .mediaBox)
            thumb.draw(in: ctx.format.bounds)
        }
        guard let png = image.pngData() else { throw PdfError.Platform(detail: "no image") }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("pdf-page-\(UUID().uuidString).png")
        do { try png.write(to: url) } catch { throw PdfError.Platform(detail: error.localizedDescription) }
        return url.path
    }
}

enum PdfKitDocument {
    /// The document at `path`, unlocked with `password`.
    static func open(path: String, password: String?) throws -> PDFDocument {
        guard FileManager.default.fileExists(atPath: path) else { throw PdfError.NotFound(path: path) }
        guard let doc = PDFDocument(url: URL(fileURLWithPath: path)) else { throw PdfError.Invalid(detail: "\(path) is not a PDF") }
        if doc.isLocked && !(password.map { doc.unlock(withPassword: $0) } ?? false) { throw PdfError.PasswordRequired }
        return doc
    }

    /// A page's size as shown (rotation applied), in points.
    static func size(of page: PDFPage) -> CGSize {
        let b = page.bounds(for: .mediaBox)
        return page.rotation % 180 == 0 ? b.size : CGSize(width: b.height, height: b.width)
    }
}

/// A move app logic asked a view for.
public enum PdfCommand: Sendable {
    case page(Int, Bool)
    case scale(Double)
}

/// What app logic set for one view.
@MainActor @Observable public final class PdfState {
    /// `PdfOptions::default()` of the contract until app logic sets options.
    public internal(set) var options = PdfOptions(
        password: nil, page: 1, scale: 1, minScale: 1, maxScale: 3, fitPolicy: .both, horizontal: false,
        paging: false, rightToLeft: false, singlePage: false, spacing: 10, showsHorizontalScrollIndicator: true,
        showsVerticalScrollIndicator: true, doubleTapZoom: true, renderAnnotations: true, antialiasing: true,
        showsActivityIndicator: true, background: nil)
    /// The last move asked for, and a number that grows with each.
    public internal(set) var command: PdfCommand?
    public internal(set) var serial = 0

    func ask(_ c: PdfCommand) {
        command = c
        serial += 1
    }
}

/// The state of every view (by id), the views on screen, and the events of all views.
public final class PdfHub: @unchecked Sendable {
    public static let shared = PdfHub()
    @MainActor private var states: [String: PdfState] = [:]
    @MainActor var views: [String: PdfHostView] = [:]
    private let lock = NSLock()
    private var waiting: [CheckedContinuation<PdfEvent, Never>] = []
    private var queued: [PdfEvent] = []

    @MainActor public func state(_ id: String) -> PdfState {
        if let s = states[id] { return s }
        let s = PdfState()
        states[id] = s
        return s
    }

    func send(_ e: PdfEvent) {
        let cont: CheckedContinuation<PdfEvent, Never>? = lock.withLock {
            if waiting.isEmpty {
                queued.append(e)
                return nil
            }
            return waiting.removeFirst()
        }
        cont?.resume(returning: e)
    }

    func nextEvent() async -> PdfEvent {
        await withCheckedContinuation { cont in
            lock.withLock {
                if queued.isEmpty {
                    waiting.append(cont)
                } else {
                    cont.resume(returning: queued.removeFirst())
                }
            }
        }
    }
}

/// The `pdf_view(id, path)` on iOS: PDFKit's `PDFView`.
public struct RNPdf: UIViewRepresentable {
    let id: String
    let path: String

    public init(id: String, path: String) {
        self.id = id
        self.path = path
    }

    public func makeUIView(context: Context) -> PdfHostView {
        let v = PdfHostView(id: id)
        PdfHub.shared.views[id] = v
        return v
    }

    public func updateUIView(_ v: PdfHostView, context: Context) {
        let s = PdfHub.shared.state(id)
        v.update(path: path, options: s.options, command: s.command, serial: s.serial)
    }

    public static func dismantleUIView(_ v: PdfHostView, coordinator: ()) {
        if PdfHub.shared.views[v.id] === v { PdfHub.shared.views[v.id] = nil }
    }
}

/// A `PDFView` with a spinner, applying options and reporting what the user does.
public final class PdfHostView: UIView, PDFViewDelegate, UIGestureRecognizerDelegate {
    let id: String
    private let pdf = PDFView()
    private let spinner = UIActivityIndicatorView(style: .large)
    private var path: String?
    private var password: String?
    private var options: PdfOptions?
    private var serial = 0
    private var loading = false
    /// Relative scale (1: fitted) to keep across size changes.
    private var relative = 1.0
    private var reportedPage = 0
    private var reportedScale = 1.0
    private var applyingScale = false
    private var matches: [PDFSelection] = []
    /// Scrolling, watched: PDFKit does not announce every page change (a followed link, for one).
    private var offsets: [NSKeyValueObservation] = []
    private var settled: DispatchWorkItem?
    private lazy var singleTap = UITapGestureRecognizer(target: self, action: #selector(tapped(_:)))
    private lazy var doubleTap: UITapGestureRecognizer = {
        let g = UITapGestureRecognizer(target: self, action: #selector(doubleTapped(_:)))
        g.numberOfTapsRequired = 2
        return g
    }()

    init(id: String) {
        self.id = id
        super.init(frame: .zero)
        pdf.translatesAutoresizingMaskIntoConstraints = false
        pdf.autoScales = false
        pdf.delegate = self
        addSubview(pdf)
        spinner.translatesAutoresizingMaskIntoConstraints = false
        spinner.hidesWhenStopped = true
        addSubview(spinner)
        NSLayoutConstraint.activate([
            pdf.leadingAnchor.constraint(equalTo: leadingAnchor), pdf.trailingAnchor.constraint(equalTo: trailingAnchor),
            pdf.topAnchor.constraint(equalTo: topAnchor), pdf.bottomAnchor.constraint(equalTo: bottomAnchor),
            spinner.centerXAnchor.constraint(equalTo: centerXAnchor), spinner.centerYAnchor.constraint(equalTo: centerYAnchor),
        ])
        for g in [singleTap, doubleTap] {
            g.delegate = self
            pdf.addGestureRecognizer(g)
        }
        NotificationCenter.default.addObserver(self, selector: #selector(pageChanged), name: .PDFViewPageChanged, object: pdf)
        NotificationCenter.default.addObserver(self, selector: #selector(visiblePagesChanged), name: .PDFViewVisiblePagesChanged, object: pdf)
        NotificationCenter.default.addObserver(self, selector: #selector(scaleChanged), name: .PDFViewScaleChanged, object: pdf)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    // MARK: Updates from app logic

    func update(path: String, options: PdfOptions, command: PdfCommand?, serial: Int) {
        let reload = path != self.path || (pdf.document == nil && options.password != password)
        let old = self.options
        self.options = options
        if reload {
            self.path = path
            load(path: path, password: options.password)
        } else if pdf.document != nil, old != options {
            apply(options, keepPage: true)
        }
        if serial != self.serial, let command {
            self.serial = serial
            if pdf.document != nil { run(command) }
        }
    }

    private func load(path: String, password: String?) {
        self.password = password
        pdf.document = nil
        matches = []
        loading = true
        if options?.showsActivityIndicator ?? true { spinner.startAnimating() }
        let url = URL(fileURLWithPath: path)
        // Parsing runs off the main thread; the result comes back to this view, if it is still there.
        let done: @MainActor (PDFDocument?, Bool) -> Void = { [weak self] doc, exists in
            self?.loaded(doc, path: path, exists: exists, password: password)
        }
        Task.detached(priority: .userInitiated) {
            let exists = FileManager.default.fileExists(atPath: path)
            let doc = exists ? PDFDocument(url: url) : nil
            await done(doc, exists)
        }
    }

    private func loaded(_ doc: PDFDocument?, path: String, exists: Bool, password: String?) {
        guard path == self.path else { return }
        loading = false
        spinner.stopAnimating()
        guard let doc else {
            PdfHub.shared.send(.failed(view: id, message: exists ? "\(path) is not a PDF" : "no file at \(path)"))
            return
        }
        if doc.isLocked {
            guard let password, doc.unlock(withPassword: password) else {
                PdfHub.shared.send(.passwordRequired(view: id, wrongPassword: password != nil))
                return
            }
        }
        pdf.document = doc
        reportedPage = 0
        apply(options ?? PdfHub.shared.state(id).options, keepPage: false)
        let first = doc.page(at: 0).map(PdfKitDocument.size(of:)) ?? .zero
        let title = doc.documentAttributes?[PDFDocumentAttribute.titleAttribute] as? String ?? ""
        var outline: [OutlineItem] = []
        func walk(_ item: PDFOutline, level: UInt32) {
            for i in 0..<item.numberOfChildren {
                guard let child = item.child(at: i) else { continue }
                let page = child.destination?.page.map { doc.index(for: $0) + 1 } ?? 0
                outline.append(OutlineItem(title: child.label ?? "", page: UInt32(max(page, 0)), level: level))
                walk(child, level: level + 1)
            }
        }
        if let root = doc.outlineRoot { walk(root, level: 0) }
        PdfHub.shared.send(.loaded(view: id, pages: UInt32(doc.pageCount), pageWidth: first.width, pageHeight: first.height, title: title, outline: outline))
        pageChanged()
    }

    private func apply(_ o: PdfOptions, keepPage: Bool) {
        guard let doc = pdf.document else { return }
        let current = keepPage ? pdf.currentPage : doc.page(at: max(0, min(Int(o.page) - 1, doc.pageCount - 1)))
        pdf.displayDirection = o.horizontal ? .horizontal : .vertical
        pdf.displaysRTL = o.rightToLeft
        if o.singlePage {
            pdf.usePageViewController(false)
            pdf.displayMode = .singlePage
        } else if o.paging {
            pdf.displayMode = .singlePage
            pdf.usePageViewController(true, withViewOptions: [UIPageViewController.OptionsKey.interPageSpacing: o.spacing])
        } else {
            pdf.usePageViewController(false)
            pdf.displayMode = .singlePageContinuous
        }
        let half = o.spacing / 2
        pdf.displaysPageBreaks = o.spacing > 0
        pdf.pageBreakMargins = o.horizontal ? UIEdgeInsets(top: 0, left: half, bottom: 0, right: half) : UIEdgeInsets(top: half, left: 0, bottom: half, right: 0)
        pdf.backgroundColor = o.background.map(Self.color) ?? .secondarySystemBackground
        pdf.interpolationQuality = o.antialiasing ? .high : .none
        for i in 0..<doc.pageCount { doc.page(at: i)?.displaysAnnotations = o.renderAnnotations }
        doubleTap.isEnabled = o.doubleTapZoom
        if o.doubleTapZoom { singleTap.require(toFail: doubleTap) }
        setScrollIndicators(o)
        relative = keepPage ? relative : o.scale
        layoutIfNeeded()
        fitScale(to: o)
        if o.singlePage {
            if let p = doc.page(at: 0) { pdf.go(to: p) }
        } else if let current {
            pdf.go(to: current)
        }
    }

    private func run(_ c: PdfCommand) {
        guard let doc = pdf.document, let o = options else { return }
        switch c {
        case let .page(n, animated):
            guard !o.singlePage, let p = doc.page(at: max(0, min(n - 1, doc.pageCount - 1))) else { return }
            if animated { UIView.animate(withDuration: 0.3) { self.pdf.go(to: p) } } else { pdf.go(to: p) }
        case let .scale(s):
            relative = min(max(s, o.minScale), o.maxScale)
            fitScale(to: o)
        }
    }

    // MARK: Scale

    /// The scale factor showing the current page as `fit_policy` says.
    private func fit(_ o: PdfOptions) -> CGFloat {
        guard let page = pdf.currentPage ?? pdf.document?.page(at: 0), bounds.width > 0, bounds.height > 0 else { return 1 }
        let size = PdfKitDocument.size(of: page)
        let m = pdf.pageBreakMargins
        let w = (bounds.width - m.left - m.right) / max(size.width, 1)
        let h = (bounds.height - m.top - m.bottom) / max(size.height, 1)
        switch o.fitPolicy {
        case .width: return w
        case .height: return h
        case .both: return min(w, h)
        }
    }

    private func fitScale(to o: PdfOptions) {
        let f = fit(o)
        applyingScale = true
        pdf.minScaleFactor = f * o.minScale
        pdf.maxScaleFactor = f * o.maxScale
        pdf.scaleFactor = f * min(max(relative, o.minScale), o.maxScale)
        applyingScale = false
        reportScale()
    }

    public override func layoutSubviews() {
        let old = pdf.bounds.size
        super.layoutSubviews()
        if pdf.bounds.size != old, pdf.document != nil, let o = options { fitScale(to: o) }
    }

    @objc private func scaleChanged() {
        guard !applyingScale, let o = options else { return }
        relative = pdf.scaleFactor / fit(o)
        reportScale()
    }

    private func reportScale() {
        guard pdf.document != nil, let o = options else { return }
        let s = Double(pdf.scaleFactor / fit(o))
        if abs(s - reportedScale) > 0.001 {
            reportedScale = s
            PdfHub.shared.send(.scaleChanged(view: id, scale: s))
        }
    }

    /// Now, and once more when the scrolling has stopped: an animated move (a followed link) may end
    /// without a last offset change for the page it lands on.
    @objc private func visiblePagesChanged() { scrolled() }

    private func scrolled() {
        pageChanged()
        settled?.cancel()
        let check = DispatchWorkItem { [weak self] in self?.pageChanged() }
        settled = check
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.35, execute: check)
    }

    @objc private func pageChanged() {
        guard let doc = pdf.document, let o = options else { return }
        // Scrolling, the page mostly in view: the one under the view's middle (as on Android).
        let middle = o.paging || o.singlePage ? nil : pdf.page(for: CGPoint(x: pdf.bounds.midX, y: pdf.bounds.midY), nearest: true)
        guard let p = middle ?? pdf.currentPage else { return }
        let n = doc.index(for: p) + 1
        if n != reportedPage {
            reportedPage = n
            PdfHub.shared.send(.pageChanged(view: id, page: UInt32(n), pages: UInt32(doc.pageCount)))
        }
    }

    // MARK: Gestures

    public func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool {
        // PDFView's own recognizers (scrolling, links, text selection) keep working.
        !(g === singleTap && other === doubleTap) && !(g === doubleTap && other === singleTap)
    }

    @objc private func tapped(_ g: UITapGestureRecognizer) {
        let at = g.location(in: pdf)
        guard let doc = pdf.document, let page = pdf.page(for: at, nearest: false) else { return }
        let p = pdf.convert(at, to: page)
        // Links are followed (or reported) by PDFView itself.
        if page.annotation(at: p)?.type == "Link" { return }
        let b = page.bounds(for: pdf.displayBox)
        PdfHub.shared.send(.tapped(view: id, page: UInt32(doc.index(for: page) + 1), x: p.x - b.minX, y: b.maxY - p.y))
    }

    @objc private func doubleTapped(_ g: UITapGestureRecognizer) {
        guard let o = options, pdf.document != nil else { return }
        let at = g.location(in: pdf)
        let page = pdf.page(for: at, nearest: true)
        let target = page.map { pdf.convert(at, to: $0) }
        // Fitted → twice → the maximum → fitted.
        let next = relative < 1.99 ? min(2, o.maxScale) : relative < o.maxScale - 0.01 ? o.maxScale : max(1, o.minScale)
        relative = next
        UIView.animate(withDuration: 0.25) {
            self.fitScale(to: o)
            if let page, let target {
                let size = CGSize(width: self.pdf.bounds.width / self.pdf.scaleFactor, height: self.pdf.bounds.height / self.pdf.scaleFactor)
                self.pdf.go(to: CGRect(x: target.x - size.width / 2, y: target.y - size.height / 2, width: size.width, height: size.height), on: page)
            }
        }
    }

    public func pdfViewWillClick(onLink sender: PDFView, with url: URL) {
        // Not opened here: the app decides.
        PdfHub.shared.send(.linkPressed(view: id, uri: url.absoluteString))
    }

    // MARK: Search

    func search(_ text: String) -> [SearchMatch] {
        guard let doc = pdf.document else { return [] }
        matches = text.isEmpty ? [] : doc.findString(text, withOptions: [.caseInsensitive])
        for m in matches { m.color = UIColor.systemYellow.withAlphaComponent(0.5) }
        pdf.highlightedSelections = matches.isEmpty ? nil : matches
        if !matches.isEmpty { showMatch(0) }
        return matches.map { m in SearchMatch(page: UInt32((m.pages.first.map { doc.index(for: $0) } ?? 0) + 1)) }
    }

    func showMatch(_ i: Int) {
        guard matches.indices.contains(i) else { return }
        for (k, m) in matches.enumerated() {
            m.color = k == i ? UIColor.systemOrange.withAlphaComponent(0.6) : UIColor.systemYellow.withAlphaComponent(0.5)
        }
        pdf.highlightedSelections = matches
        // Near the top of the view, not wherever a minimal scroll leaves it: so the match's page is
        // the page in view. Destinations are page points, y growing upwards.
        guard let page = matches[i].pages.first else { return }
        let b = matches[i].bounds(for: page)
        pdf.go(to: PDFDestination(page: page, at: CGPoint(x: max(0, b.minX - 20), y: b.maxY + 40)))
        // PDFKit does not always announce a page change made this way, nor scroll at once: report it
        // once laid out, and again once the move has settled.
        DispatchQueue.main.async { [weak self] in self?.pageChanged() }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) { [weak self] in self?.pageChanged() }
    }

    // MARK: Helpers

    private func setScrollIndicators(_ o: PdfOptions) {
        func scrollViews(_ v: UIView) -> [UIScrollView] {
            ((v as? UIScrollView).map { [$0] } ?? []) + v.subviews.flatMap(scrollViews)
        }
        let all = scrollViews(pdf)
        for s in all {
            s.showsHorizontalScrollIndicator = o.showsHorizontalScrollIndicator
            s.showsVerticalScrollIndicator = o.showsVerticalScrollIndicator
        }
        offsets = all.map { s in
            s.observe(\.contentOffset) { [weak self] _, _ in
                DispatchQueue.main.async { self?.scrolled() }
            }
        }
    }

    static func color(_ argb: UInt32) -> UIColor {
        UIColor(
            red: CGFloat((argb >> 16) & 0xFF) / 255, green: CGFloat((argb >> 8) & 0xFF) / 255,
            blue: CGFloat(argb & 0xFF) / 255, alpha: CGFloat((argb >> 24) & 0xFF) / 255)
    }
}
