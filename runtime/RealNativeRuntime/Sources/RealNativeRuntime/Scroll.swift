// `scroll(..)` from Rust: a scroll view with the props, events and methods listed in the scroll
// parity table. Mirrors Scroll.kt. SwiftUI only (iOS 18 APIs): `ScrollPosition`,
// `onScrollGeometryChange`, `onScrollPhaseChange`, `scrollIndicatorsFlash`.
// - vertical: takes the size it is offered; the content is as wide as the scroll view (generated with
//   fillWidth) and as tall as it needs;
// - horizontal: takes the offered width and is as tall as its content;
// - `paging`: stops on multiples of the scroll view's size; `indicators`, `enabled`;
// - nothing crosses into Rust per frame: `onScroll` is throttled (`throttleMs`, at least 50 ms, checked
//   by the generator) and delivers the last offset when scrolling stops.
// Nested scroll views (either axis) are handled by SwiftUI/UIKit as in any iOS app.
import SwiftUI
import UIKit

/// Scroll metrics in points: content offset, content size, viewport size.
///
/// The UIKit model: `contentOffset` is 0 at the content start and `-top` at rest with a top
/// inset; the viewport is the scroll view's frame. SwiftUI's `containerSize` excludes the insets
/// (content margins and a safe-area edge the scroll view reaches), so they are added back; the farthest
/// offset is content + bottom inset - viewport (measured on iOS 26: content 228, margins 40/40, frame 120,
/// container 40, offset at the end 148).
public struct RNScrollMetrics: Sendable, Equatable {
    public let x, y, contentWidth, contentHeight, viewportWidth, viewportHeight: Double
    /// Content margins plus safe-area insets (`ScrollGeometry.contentInsets`).
    let insets: EdgeInsets

    init(_ g: ScrollGeometry) {
        x = g.contentOffset.x
        y = g.contentOffset.y
        contentWidth = g.contentSize.width
        contentHeight = g.contentSize.height
        insets = g.contentInsets
        viewportWidth = g.containerSize.width + g.contentInsets.leading + g.contentInsets.trailing
        viewportHeight = g.containerSize.height + g.contentInsets.top + g.contentInsets.bottom
    }

    /// A `ScrollPosition` point for an app offset: SwiftUI's points start at the top/leading inset.
    func positionPoint(x: Double, y: Double) -> CGPoint {
        CGPoint(x: x + insets.leading, y: y + insets.top)
    }
}

/// Methods of a `ui.scroll_ref()`: scroll to an offset, to the end, flash the indicators; on a list
/// also to a row (by index or id) or a section.
@MainActor @Observable public final class RNScrollController {
    enum Request: Equatable {
        case to(x: Double, y: Double, animated: Bool)
        case toEnd(animated: Bool)
        case toIndex(Int, position: Double, animated: Bool)
        case toId(String, position: Double, animated: Bool)
        case toSection(Int, animated: Bool)
        case toStart(animated: Bool)
    }

    private(set) var request: Request?
    private(set) var requestCount = 0
    private(set) var flashCount = 0

    public init() {}

    public func scrollTo(x: Double, y: Double, animated: Bool) { send(.to(x: x, y: y, animated: animated)) }
    public func scrollToEnd(animated: Bool) { send(.toEnd(animated: animated)) }
    public func flashIndicators() { flashCount += 1 }
    public func scrollToIndex(_ index: Int, position: Double = 0, animated: Bool) {
        send(.toIndex(index, position: position, animated: animated))
    }
    public func scrollToId(_ id: String, position: Double = 0, animated: Bool) {
        send(.toId(id, position: position, animated: animated))
    }
    public func scrollToSection(_ index: Int, animated: Bool) { send(.toSection(index, animated: animated)) }
    func scrollToStart(animated: Bool) { send(.toStart(animated: animated)) }

    private func send(_ r: Request) {
        request = r
        requestCount += 1
    }
}

/// How a list finds its rows for `scroll_to_index` / `scroll_to_id` / `scroll_to_section` and
/// `initial_scroll_index`: the scroll target identity of a row index, the index of a row id, the
/// identity of a section header.
public struct RNRowTargets {
    let idOfIndex: (Int) -> (any Hashable & Sendable)?
    let indexOfId: (String) -> Int?
    let idOfSection: (Int) -> (any Hashable & Sendable)?
    let initialIndex: Int?

    public init(idOfIndex: @escaping (Int) -> (any Hashable & Sendable)?, indexOfId: @escaping (String) -> Int?,
                idOfSection: @escaping (Int) -> (any Hashable & Sendable)? = { _ in nil }, initialIndex: Int? = nil) {
        self.idOfIndex = idOfIndex
        self.indexOfId = indexOfId
        self.idOfSection = idOfSection
        self.initialIndex = initialIndex
    }
}

public struct RNScroll<Content: View>: View {
    let horizontal: Bool
    let paging: Bool
    let indicators: Bool
    let enabled: Bool
    let snap: RNSnapConfig
    let contentInset: EdgeInsets?
    let indicatorInsets: EdgeInsets?
    let centerContent: Bool
    /// The content is at least as large as the scroll view along the scroll axis (`flex(..)` on the
    /// content; Android's `fillViewport`), so `justify` places it within the visible area.
    let fillViewport: Bool
    let bounces: Bool
    let alwaysBounce: Bool?
    let refresh: RNRefreshConfig?
    let controller: RNScrollController?
    let rows: RNRowTargets?
    let contentOffset: CGPoint?
    let throttleMs: Double
    let keyboardPersistTaps: Bool
    let keyboardDismiss: RNKeyboardDismiss
    let onScroll, onScrollBeginDrag, onScrollEndDrag, onMomentumScrollBegin, onMomentumScrollEnd,
        onContentSizeChange: ((RNScrollMetrics) -> Void)?
    /// Every geometry change, unthrottled (lists: end reached, distance from the start); never
    /// crosses into Rust itself.
    let onMetrics: ((RNScrollMetrics) -> Void)?
    let content: Content

    @State private var position = ScrollPosition()
    @State private var metrics: RNScrollMetrics?
    @State private var momentum = false
    @State private var offsetApplied = false
    @State private var offsetTries = 0
    @State private var sizeReported = false
    @State private var lastScroll = Date.distantPast
    @State private var trailing: Task<Void, Never>?
    @State private var tracker = RNScrollTracker()
    @State private var viewport: CGSize = .zero
    @State private var initialIndexDone = false
    /// Scrolls to rows by identity with their anchor honored, also rows a lazy stack has not built
    /// yet (`ScrollPosition.scrollTo(id:)` only brings those into view).
    @State private var reader: ScrollViewProxy?

    public init(horizontal: Bool = false, paging: Bool = false, indicators: Bool = true, enabled: Bool = true,
                snapInterval: Double? = nil, snapOffsets: [Double]? = nil, snapAlignment: RNSnapAlignment = .start,
                snapToStart: Bool = true, snapToEnd: Bool = true, disableIntervalMomentum: Bool = false,
                decelerationRate: Double? = nil,
                contentInset: EdgeInsets? = nil, indicatorInsets: EdgeInsets? = nil, centerContent: Bool = false,
                fillViewport: Bool = false, bounces: Bool = true, alwaysBounce: Bool? = nil,
                refreshing: Bool = false, refreshTint: UInt32? = nil, refreshTitle: String? = nil,
                refreshEnabled: Bool = true, onRefresh: (() -> Void)? = nil,
                controller: RNScrollController? = nil, rows: RNRowTargets? = nil,
                contentOffset: CGPoint? = nil, throttleMs: Double = 100,
                keyboardPersistTaps: Bool = false, keyboardDismiss: RNKeyboardDismiss = .none,
                onMetrics: ((RNScrollMetrics) -> Void)? = nil,
                onScroll: ((RNScrollMetrics) -> Void)? = nil,
                onScrollBeginDrag: ((RNScrollMetrics) -> Void)? = nil,
                onScrollEndDrag: ((RNScrollMetrics) -> Void)? = nil,
                onMomentumScrollBegin: ((RNScrollMetrics) -> Void)? = nil,
                onMomentumScrollEnd: ((RNScrollMetrics) -> Void)? = nil,
                onContentSizeChange: ((RNScrollMetrics) -> Void)? = nil,
                @ViewBuilder content: () -> Content) {
        self.horizontal = horizontal
        self.paging = paging
        self.indicators = indicators
        self.enabled = enabled
        self.snap = RNSnapConfig(horizontal: horizontal, interval: snapInterval, offsets: snapOffsets,
                                 align: snapAlignment, toStart: snapToStart, toEnd: snapToEnd,
                                 nextOnly: disableIntervalMomentum, rate: decelerationRate)
        self.contentInset = contentInset
        self.indicatorInsets = indicatorInsets
        self.centerContent = centerContent
        self.fillViewport = fillViewport
        self.bounces = bounces
        self.alwaysBounce = alwaysBounce
        self.refresh = onRefresh.map {
            RNRefreshConfig(refreshing: refreshing, tint: refreshTint, title: refreshTitle, enabled: refreshEnabled, onRefresh: $0)
        }
        self.controller = controller
        self.rows = rows
        self.contentOffset = contentOffset
        self.throttleMs = throttleMs
        self.keyboardPersistTaps = keyboardPersistTaps
        self.keyboardDismiss = keyboardDismiss
        self.onScroll = onScroll
        self.onScrollBeginDrag = onScrollBeginDrag
        self.onScrollEndDrag = onScrollEndDrag
        self.onMomentumScrollBegin = onMomentumScrollBegin
        self.onMomentumScrollEnd = onMomentumScrollEnd
        self.onContentSizeChange = onContentSizeChange
        self.onMetrics = onMetrics
        self.content = content()
    }

    public var body: some View {
        let inset = contentInset ?? EdgeInsets()
        let minMain = !fillViewport ? 0
            : horizontal ? viewport.width - inset.leading - inset.trailing
            : viewport.height - inset.top - inset.bottom
        let scroll = ScrollView(horizontal ? .horizontal : .vertical) {
            sized(minMain).background {
                if let refresh { RNRefreshProbe(config: refresh) }
                if !bounces { RNNoBounceProbe() }
            }
        }
            .scrollPosition($position)
            .scrollIndicators(indicators ? .automatic : .hidden)
            .scrollIndicatorsFlash(trigger: controller?.flashCount ?? 0)
            .scrollDisabled(!enabled)
            .rnScrollKeyboard(persistTaps: keyboardPersistTaps, dismiss: keyboardDismiss)
            .onScrollGeometryChange(for: RNScrollMetrics.self, of: { RNScrollMetrics($0) }) { _, m in
                geometryChanged(m)
            }
            .onScrollPhaseChange { old, new, context in
                phaseChanged(old, new, RNScrollMetrics(context.geometry))
            }
            .onChange(of: controller?.requestCount) { _, _ in
                if let r = controller?.request { perform(r) }
            }
        ScrollViewReader { p in
            withTarget(withInsets(scroll)).onAppear { reader = p }
        }
            .onGeometryChange(for: CGSize.self) { $0.size } action: { if fillViewport { viewport = $0 } }
            .fixedSize(horizontal: false, vertical: horizontal)
    }

    /// Only with `fillViewport`: a layout around lazy content would measure all of it.
    @ViewBuilder private func sized(_ minMain: CGFloat) -> some View {
        if fillViewport {
            RNMinMainSize(horizontal: horizontal, min: max(minMain, 0)) { content }
        } else {
            content
        }
    }

    /// Content and indicator insets as SwiftUI content margins (content and indicators
    /// separately, as in UIKit), `centerContent` as the alignment anchor for content smaller than the
    /// scroll view.
    @ViewBuilder private func withInsets(_ scroll: some View) -> some View {
        scroll
            .contentMargins(.all, contentInset ?? EdgeInsets(), for: .scrollContent)
            .contentMargins(.all, indicatorInsets ?? EdgeInsets(), for: .scrollIndicators)
            .defaultScrollAnchor(centerContent ? .center : nil, for: .alignment)
            .scrollBounceBehavior(alwaysBounce == false ? .basedOnSize : .always,
                                  axes: alwaysBounce == nil ? [] : (horizontal ? .horizontal : .vertical))
    }

    @ViewBuilder private func withTarget(_ scroll: some View) -> some View {
        Group {
            if paging {
                scroll.scrollTargetBehavior(.paging)
            } else if snap.isActive {
                scroll.scrollTargetBehavior(RNScrollTargetBehavior(config: snap, tracker: tracker))
            } else {
                scroll
            }
        }
    }

    private func geometryChanged(_ m: RNScrollMetrics) {
        let old = metrics
        metrics = m
        tracker.offset = horizontal ? m.x : m.y
        onMetrics?(m)
        guard m.contentWidth > 0 || m.contentHeight > 0 else { return }
        if !offsetApplied {
            // Not during the geometry update itself (ignored there): on the next turn of the run loop.
            // A request made before the scroll view is in a window (first layout inside a
            // `NavigationStack`) can be dropped, so it is repeated until the offset is there (at most 5
            // times). The content size is reported once the scroll view is at that offset.
            if let o = contentOffset, o != .zero || contentInset != nil,
               abs(m.x - o.x) > 0.5 || abs(m.y - o.y) > 0.5, offsetTries < 5 {
                offsetTries += 1
                Task { @MainActor in position.scrollTo(point: m.positionPoint(x: o.x, y: o.y)) }
                return
            }
            offsetApplied = true
        }
        if !initialIndexDone {
            initialIndexDone = true
            if let i = rows?.initialIndex, i > 0 {
                Task { @MainActor in perform(.toIndex(i, position: 0, animated: false)) }
            }
        }
        if old?.contentWidth != m.contentWidth || old?.contentHeight != m.contentHeight || !sizeReported {
            sizeReported = true
            onContentSizeChange?(m)
        }
        if let old, old.x != m.x || old.y != m.y { scrolled() }
    }

    /// `onScroll` at most every `throttleMs`; the last offset is always delivered.
    private func scrolled() {
        guard onScroll != nil else { return }
        let interval = throttleMs / 1000
        let since = Date().timeIntervalSince(lastScroll)
        if since >= interval {
            emitScroll()
        } else if trailing == nil {
            trailing = Task { @MainActor in
                try? await Task.sleep(for: .seconds(interval - since))
                if !Task.isCancelled { emitScroll() }
            }
        }
    }

    private func emitScroll() {
        trailing?.cancel()
        trailing = nil
        lastScroll = Date()
        if let m = metrics { onScroll?(m) }
    }

    private func phaseChanged(_ old: ScrollPhase, _ new: ScrollPhase, _ m: RNScrollMetrics) {
        if new == .interacting && old != .interacting { onScrollBeginDrag?(m) }
        if old == .interacting && new != .interacting { onScrollEndDrag?(m) }
        // After the finger lifts the view glides (or a paging view settles) before it is idle.
        if old == .interacting && new == .decelerating && !momentum {
            momentum = true
            onMomentumScrollBegin?(m)
        }
        if momentum && new == .idle {
            momentum = false
            if onScroll != nil { emitScroll() }
            onMomentumScrollEnd?(m)
        }
    }

    private func perform(_ r: RNScrollController.Request) {
        switch r {
        case let .to(x, y, animated):
            guard let m = metrics else { return }
            // Clamped to the scroll range, insets included.
            let i = m.insets
            let minX = -i.leading, minY = -i.top
            let maxX = max(minX, m.contentWidth + i.trailing - m.viewportWidth)
            let maxY = max(minY, m.contentHeight + i.bottom - m.viewportHeight)
            let p = m.positionPoint(x: min(max(minX, x), maxX), y: min(max(minY, y), maxY))
            if animated { withAnimation { position.scrollTo(point: p) } } else { position.scrollTo(point: p) }
        case let .toEnd(animated):
            let edge: Edge = horizontal ? .trailing : .bottom
            if animated { withAnimation { position.scrollTo(edge: edge) } } else { position.scrollTo(edge: edge) }
        case let .toIndex(i, pos, animated):
            if let id = rows?.idOfIndex(i) { scroll(to: id, pos, animated) }
        case let .toId(key, pos, animated):
            if let i = rows?.indexOfId(key), let id = rows?.idOfIndex(i) { scroll(to: id, pos, animated) }
        case let .toStart(animated):
            let edge: Edge = horizontal ? .leading : .top
            if animated { withAnimation { position.scrollTo(edge: edge) } } else { position.scrollTo(edge: edge) }
        case let .toSection(i, animated):
            if let id = rows?.idOfSection(i) { scroll(to: id, 0, animated) }
        }
    }

    /// A row (its scroll target identity) at `pos` of the visible area: 0 start, 1 end.
    private func scroll(to id: any Hashable & Sendable, _ pos: Double, _ animated: Bool) {
        let anchor = horizontal ? UnitPoint(x: pos, y: 0.5) : UnitPoint(x: 0.5, y: pos)
        guard let reader else { return }
        if animated {
            withAnimation { reader.scrollTo(id, anchor: anchor) }
        } else {
            reader.scrollTo(id, anchor: anchor)
        }
    }
}

/// Snapping and deceleration settings of a scroll view.
struct RNSnapConfig {
    var horizontal: Bool
    var interval: Double?
    var offsets: [Double]?
    var align: RNSnapAlignment
    var toStart: Bool
    var toEnd: Bool
    var nextOnly: Bool
    var rate: Double?

    var snaps: Bool { interval != nil || offsets != nil }
    var isActive: Bool { snaps || rate != nil }
}

/// The current offset along the scroll axis, read when the finger lifts.
@MainActor final class RNScrollTracker {
    var offset: Double = 0
}

/// Where a released scroll view comes to rest: the system's projection scaled for the deceleration
/// rate, then moved to a snap point (`RNSnap`, shared with Android).
struct RNScrollTargetBehavior: ScrollTargetBehavior {
    let config: RNSnapConfig
    let tracker: RNScrollTracker

    func updateTarget(_ target: inout ScrollTarget, context: TargetContext) {
        let h = config.horizontal
        let viewport = Double(h ? context.containerSize.width : context.containerSize.height)
        let content = Double(h ? context.contentSize.width : context.contentSize.height)
        let maxOffset = max(0, content - viewport)
        let current = MainActor.assumeIsolated { tracker.offset }
        var projected = Double(h ? target.rect.minX : target.rect.minY)
        if let r = config.rate { projected = current + (projected - current) * RNSnap.decelerationFactor(r) }
        if config.snaps {
            let points = RNSnap.points(interval: config.interval, offsets: config.offsets, align: config.align,
                                       viewport: viewport, max: maxOffset,
                                       snapToStart: config.toStart, snapToEnd: config.toEnd)
            // A slow release projects (almost) where the finger lifted.
            let direction = abs(projected - current) < 1 ? 0 : (projected > current ? 1 : -1)
            projected = RNSnap.target(points: points, current: current, projected: projected, direction: direction,
                                      nextOnly: config.nextOnly,
                                      freeBefore: config.toStart ? nil : config.offsets?.first,
                                      freeAfter: config.toEnd ? nil : config.offsets?.last)
        }
        projected = min(max(0, projected), maxOffset)
        if h { target.rect.origin.x = projected } else { target.rect.origin.y = projected }
    }
}

/// An empty view inside a scroll view's content that finds the `UIScrollView` behind SwiftUI's
/// `ScrollView`, for the UIKit settings SwiftUI has no modifier for.
final class RNScrollViewProbe: UIView {
    var found: ((UIScrollView) -> Void)?
    private(set) weak var scrollView: UIScrollView?
    override func didMoveToWindow() {
        super.didMoveToWindow()
        var s = superview
        while let v = s, !(v is UIScrollView) { s = v.superview }
        if let sv = s as? UIScrollView {
            scrollView = sv
            found?(sv)
        }
    }
}

/// SwiftUI's `scrollBounceBehavior` only stops bouncing when the content fits, so
/// `UIScrollView.bounces` is turned off directly, again after each SwiftUI update (SwiftUI may reset it).
struct RNNoBounceProbe: UIViewRepresentable {
    func makeUIView(context: Context) -> RNScrollViewProbe {
        let v = RNScrollViewProbe()
        v.isUserInteractionEnabled = false
        v.found = { $0.bounces = false }
        return v
    }

    func updateUIView(_ v: RNScrollViewProbe, context: Context) {
        DispatchQueue.main.async { v.scrollView?.bounces = false }
    }
}

// MARK: - Pull to refresh

struct RNRefreshConfig {
    var refreshing: Bool
    var tint: UInt32?
    var title: String?
    var enabled: Bool
    var onRefresh: () -> Void
}

/// Pull to refresh with the system `UIRefreshControl` on the `UIScrollView` behind SwiftUI's
/// `ScrollView` — the control UIKit apps use. SwiftUI's `.refreshable` draws its own indicator:
/// no title, no tint of its own, and no way to show it without a pull, all of which the API needs.
/// An empty view inside the content finds the scroll view.
/// - `refreshing` is controlled by the app: after a pull the indicator stays until the
///   app turns `refreshing` on and off again; if it never turns on, it goes away 0.5 s after the pull.
/// - SwiftUI may reset `refreshControl` during its own updates, so the control is (re)installed and
///   configured after each update, on the next turn of the run loop.
struct RNRefreshProbe: UIViewRepresentable {
    let config: RNRefreshConfig

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeUIView(context: Context) -> ProbeView {
        let v = ProbeView()
        v.isUserInteractionEnabled = false
        v.found = { [weak coordinator = context.coordinator] in coordinator?.attach($0) }
        return v
    }

    func updateUIView(_ v: ProbeView, context: Context) {
        context.coordinator.update(config)
    }

    typealias ProbeView = RNScrollViewProbe

    @MainActor final class Coordinator: NSObject {
        private weak var scrollView: UIScrollView?
        private let control = UIRefreshControl()
        private var config: RNRefreshConfig?
        /// Pulled, and the app has not turned `refreshing` on yet (other updates may arrive first).
        private var awaitingApp = false

        override init() {
            super.init()
            control.addTarget(self, action: #selector(pulled), for: .valueChanged)
        }

        func attach(_ sv: UIScrollView) {
            scrollView = sv
            applyLater()
        }

        func update(_ c: RNRefreshConfig) {
            config = c
            applyLater()
        }

        private func applyLater() {
            DispatchQueue.main.async { [weak self] in MainActor.assumeIsolated { self?.apply() } }
        }

        @objc private func pulled() {
            awaitingApp = true
            config?.onRefresh()
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [weak self] in
                MainActor.assumeIsolated {
                    guard let self, self.awaitingApp else { return }
                    self.awaitingApp = false
                    if self.config?.refreshing != true { self.control.endRefreshing() }
                }
            }
        }

        private func apply() {
            guard let sv = scrollView, let c = config else { return }
            let tint = c.tint.map { UIColor(Color(rgb: $0)) }
            control.tintColor = tint
            control.attributedTitle = c.title.map {
                NSAttributedString(string: $0, attributes: tint.map { [.foregroundColor: $0] } ?? [:])
            }
            if c.enabled {
                if sv.refreshControl !== control { sv.refreshControl = control }
            } else if sv.refreshControl === control {
                sv.refreshControl = nil
            }
            if c.refreshing { awaitingApp = false }
            if c.refreshing && !control.isRefreshing && c.enabled {
                control.beginRefreshing()
                // UIKit keeps the default look for a refresh begun in code unless it is set again now.
                control.tintColor = nil
                control.tintColor = tint
                control.attributedTitle = control.attributedTitle.map { NSAttributedString(attributedString: $0) }
                control.layoutIfNeeded()
                // Shown without a pull: reveal it if the content is at (or returning to) the top.
                let top = -sv.adjustedContentInset.top
                if sv.contentOffset.y <= top + control.frame.height + 1 {
                    sv.setContentOffset(CGPoint(x: sv.contentOffset.x, y: top - control.frame.height), animated: true)
                }
            } else if !c.refreshing && control.isRefreshing && !awaitingApp {
                control.endRefreshing()
            }
        }
    }
}

/// The content at least `min` long along the scroll axis: measured at its own size, then laid out in
/// the larger box, so a flex container justifies its children within it.
struct RNMinMainSize: Layout {
    let horizontal: Bool
    let min: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let child = subviews.first else { return .zero }
        let s = child.sizeThatFits(proposal)
        return horizontal ? CGSize(width: Swift.max(s.width, min), height: s.height)
                          : CGSize(width: s.width, height: Swift.max(s.height, min))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(bounds.size))
    }
}
