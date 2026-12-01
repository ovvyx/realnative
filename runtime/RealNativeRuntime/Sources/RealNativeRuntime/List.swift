import SwiftUI

/// Lazily built rows in a scroll view: `LazyVStack` / `LazyHStack` (grids: `LazyVGrid` /
/// `LazyHGrid`) inside `RNScroll`, so pull to refresh, scroll events and `scroll_ref` methods are the
/// scroll view's.
public struct RNList<Rows: View, Header: View, Footer: View, Empty: View>: View {
    let horizontal: Bool
    /// The first row at the bottom (trailing edge when horizontal): the scroll view is mirrored and
    /// each item mirrored back (`rnListItem`), as other platforms' inverted lists do.
    let inverted: Bool
    let indicators: Bool
    let enabled: Bool
    let contentPadding: EdgeInsets?
    let refreshing: Bool
    let refreshTint: UInt32?
    let onRefresh: (() -> Void)?
    let isEmpty: Bool
    let endThreshold: Double
    let onEndReached: (() -> Void)?
    let onReorder: ((RNReorderMove) -> Void)?
    let keyboardPersistTaps: Bool
    let keyboardDismiss: RNKeyboardDismiss
    /// A grid of this many equal columns (`LazyVGrid`; rows across a horizontal list: `LazyHGrid`)
    /// when more than one.
    let columns: Int
    let columnGap: Double
    let rowGap: Double
    /// The rows are whole grid lines already (a grid with separators: the generated rows put the
    /// cells side by side and the separator between lines), stacked instead of a lazy grid.
    let gridRows: Bool
    /// `section_list`: section headers pinned while their rows scroll.
    let pinnedHeaders: Bool
    let controller: RNScrollController?
    let targets: RNRowTargets?
    /// Rows added before the visible ones keep what is on screen in place.
    let maintainPosition: Bool
    /// The first row's id and how close to the start (points) added rows scroll into view.
    let startKey: String?
    let autoscrollThreshold: Double?
    let viewableThreshold: Double
    let onViewable: ((RNViewable) -> Void)?
    let throttleMs: Double
    let onScroll, onScrollBeginDrag, onScrollEndDrag, onMomentumScrollBegin, onMomentumScrollEnd,
        onContentSizeChange: ((RNScrollMetrics) -> Void)?
    let rows: Rows
    let header: Header
    let footer: Footer
    let empty: Empty

    /// Content length (points) `on_end_reached` last fired for: once per length.
    @State private var firedFor: Double = -1
    @State private var reorder = RNReorderState()
    @State private var own = RNScrollController()
    @State private var nearStart = true
    @State private var viewable = RNViewableTracker()

    public init(horizontal: Bool = false, inverted: Bool = false, indicators: Bool = true, enabled: Bool = true,
                contentPadding: EdgeInsets? = nil,
                refreshing: Bool = false, refreshTint: UInt32? = nil, onRefresh: (() -> Void)? = nil,
                isEmpty: Bool, endThreshold: Double = 0.5, onEndReached: (() -> Void)? = nil,
                onReorder: ((RNReorderMove) -> Void)? = nil,
                keyboardPersistTaps: Bool = false, keyboardDismiss: RNKeyboardDismiss = .none,
                columns: Int = 1, columnGap: Double = 0, rowGap: Double = 0, gridRows: Bool = false,
                pinnedHeaders: Bool = false,
                controller: RNScrollController? = nil, targets: RNRowTargets? = nil,
                maintainPosition: Bool = false, startKey: String? = nil, autoscrollThreshold: Double? = nil,
                viewableThreshold: Double = 0, onViewable: ((RNViewable) -> Void)? = nil,
                throttleMs: Double = 100,
                onScroll: ((RNScrollMetrics) -> Void)? = nil,
                onScrollBeginDrag: ((RNScrollMetrics) -> Void)? = nil,
                onScrollEndDrag: ((RNScrollMetrics) -> Void)? = nil,
                onMomentumScrollBegin: ((RNScrollMetrics) -> Void)? = nil,
                onMomentumScrollEnd: ((RNScrollMetrics) -> Void)? = nil,
                onContentSizeChange: ((RNScrollMetrics) -> Void)? = nil,
                @ViewBuilder rows: () -> Rows,
                @ViewBuilder header: () -> Header,
                @ViewBuilder footer: () -> Footer,
                @ViewBuilder empty: () -> Empty) {
        self.horizontal = horizontal
        self.inverted = inverted
        self.indicators = indicators
        self.enabled = enabled
        self.contentPadding = contentPadding
        self.refreshing = refreshing
        self.refreshTint = refreshTint
        self.onRefresh = onRefresh
        self.isEmpty = isEmpty
        self.endThreshold = endThreshold
        self.onEndReached = onEndReached
        self.onReorder = onReorder
        self.keyboardPersistTaps = keyboardPersistTaps
        self.keyboardDismiss = keyboardDismiss
        self.columns = columns
        self.columnGap = columnGap
        self.rowGap = rowGap
        self.gridRows = gridRows
        self.pinnedHeaders = pinnedHeaders
        self.controller = controller
        self.targets = targets
        self.maintainPosition = maintainPosition
        self.startKey = startKey
        self.autoscrollThreshold = autoscrollThreshold
        self.viewableThreshold = viewableThreshold
        self.onViewable = onViewable
        self.throttleMs = throttleMs
        self.onScroll = onScroll
        self.onScrollBeginDrag = onScrollBeginDrag
        self.onScrollEndDrag = onScrollEndDrag
        self.onMomentumScrollBegin = onMomentumScrollBegin
        self.onMomentumScrollEnd = onMomentumScrollEnd
        self.onContentSizeChange = onContentSizeChange
        self.rows = rows()
        self.header = header()
        self.footer = footer()
        self.empty = empty()
    }

    public var body: some View {
        let watch = onEndReached != nil || autoscrollThreshold != nil
        RNScroll(horizontal: horizontal, indicators: indicators, enabled: enabled && reorder.dragging == nil,
                 refreshing: refreshing, refreshTint: refreshTint, onRefresh: onRefresh,
                 controller: controller ?? own, rows: targets,
                 throttleMs: throttleMs, keyboardPersistTaps: keyboardPersistTaps, keyboardDismiss: keyboardDismiss,
                 onMetrics: watch ? { m in metricsChanged(m) } : nil,
                 onScroll: onScroll, onScrollBeginDrag: onScrollBeginDrag, onScrollEndDrag: onScrollEndDrag,
                 onMomentumScrollBegin: onMomentumScrollBegin, onMomentumScrollEnd: onMomentumScrollEnd,
                 onContentSizeChange: onContentSizeChange) {
            Group {
                if horizontal && columns > 1 {
                    // Header and footer as tall as the grid; the grid's spacing between them.
                    LazyHStack(alignment: .top, spacing: columnGap) {
                        header
                        if isEmpty {
                            empty
                        } else if gridRows {
                            rows
                        } else {
                            LazyHGrid(
                                rows: Array(repeating: GridItem(.flexible(), spacing: rowGap, alignment: .topLeading), count: columns),
                                alignment: .top, spacing: columnGap
                            ) { rows }
                        }
                        footer
                    }
                    .scrollTargetLayout(isEnabled: maintainPosition)
                } else if horizontal {
                    LazyHStack(alignment: .top, spacing: 0) { items }
                        .scrollTargetLayout(isEnabled: maintainPosition)
                } else if columns > 1 {
                    // Header and footer across the grid, as wide as the list; the same spacing as
                    // Compose's grid puts between all of its items.
                    LazyVStack(alignment: .leading, spacing: rowGap) {
                        header
                        if isEmpty {
                            empty
                        } else if gridRows {
                            rows
                        } else {
                            LazyVGrid(
                                columns: Array(repeating: GridItem(.flexible(), spacing: columnGap, alignment: .top), count: columns),
                                alignment: .leading, spacing: rowGap
                            ) { rows }
                        }
                        footer
                    }
                    .scrollTargetLayout(isEnabled: maintainPosition)
                } else {
                    LazyVStack(alignment: .leading, spacing: 0, pinnedViews: pinnedHeaders ? [.sectionHeaders] : []) { items }
                        .scrollTargetLayout(isEnabled: maintainPosition)
                }
            }
            .padding(contentPadding ?? EdgeInsets())
            .environment(\.rnReorder, onReorder == nil ? nil : reorder)
            .environment(\.rnViewable, onViewable == nil ? nil : viewable)
            .onAppear {
                reorder.onMove = { from, to in onReorder?(RNReorderMove(from: Int64(from), to: Int64(to))) }
                viewable.configure(threshold: viewableThreshold, indexOf: targets?.indexOfId, send: onViewable)
            }
        }
        .scaleEffect(x: inverted && horizontal ? -1 : 1, y: inverted && !horizontal ? -1 : 1)
        .onChange(of: startKey) { _, _ in
            // Rows came before the first one while the list was at (or near) its start: show them.
            if autoscrollThreshold != nil, nearStart { (controller ?? own).scrollToStart(animated: true) }
        }
    }

    @ViewBuilder private var items: some View {
        header
        if isEmpty { empty } else { rows }
        footer
    }

    private func metricsChanged(_ m: RNScrollMetrics) {
        let length = horizontal ? m.contentWidth : m.contentHeight
        let visible = horizontal ? m.viewportWidth : m.viewportHeight
        let offset = horizontal ? m.x : m.y
        if let t = autoscrollThreshold { nearStart = offset <= t }
        guard onEndReached != nil, length > 0, visible > 0, length != firedFor else { return }
        if length - (offset + visible) <= endThreshold * visible {
            firedFor = length
            onEndReached?()
        }
    }
}

/// `on_viewable_items_changed`: the first and last visible row index (-1: none).
public struct RNViewable: Sendable, Equatable {
    public let first: Int64
    public let last: Int64
}

/// The visible rows of a list (each reports its own visibility), sent as a range at most every 50 ms.
@MainActor final class RNViewableTracker {
    private var visible: Set<String> = []
    private(set) var threshold: Double = 0.01
    private var indexOf: ((String) -> Int?)?
    private var send: ((RNViewable) -> Void)?
    private var sent: RNViewable?
    private var pending = false

    func configure(threshold percent: Double, indexOf: ((String) -> Int?)?, send: ((RNViewable) -> Void)?) {
        threshold = max(0.01, percent / 100)
        self.indexOf = indexOf
        self.send = send
    }

    func set(_ id: String, _ shown: Bool) {
        if shown { visible.insert(id) } else { visible.remove(id) }
        guard !pending else { return }
        pending = true
        Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(50))
            pending = false
            emit()
        }
    }

    private func emit() {
        guard let indexOf, let send else { return }
        let found = visible.compactMap(indexOf)
        let v = RNViewable(first: Int64(found.min() ?? -1), last: Int64(found.max() ?? -1))
        if v != sent {
            sent = v
            send(v)
        }
    }
}

extension EnvironmentValues {
    @Entry var rnViewable: RNViewableTracker? = nil
}

public extension View {
    /// A row of a list with `on_viewable_items_changed` (generated): reports when it is visible.
    func rnViewable(_ id: String) -> some View { modifier(RNViewableRow(id: id)) }
}

private struct RNViewableRow: ViewModifier {
    let id: String
    @Environment(\.rnViewable) private var tracker

    func body(content: Content) -> some View {
        if let tracker {
            content.onScrollVisibilityChange(threshold: tracker.threshold) { tracker.set(id, $0) }
        } else {
            content
        }
    }
}

public extension View {
    /// An item of an inverted list, mirrored back so it reads normally.
    func rnListItem(inverted: Bool, horizontal: Bool) -> some View {
        scaleEffect(x: inverted && horizontal ? -1 : 1, y: inverted && !horizontal ? -1 : 1)
    }
}

/// `on_reorder`: the moved row's old and new index.
public struct RNReorderMove: Sendable {
    public let from: Int64
    public let to: Int64
}

/// Rows of a list with `on_reorder`: their heights, the lifted row and how far it is dragged.
@MainActor @Observable final class RNReorderState {
    var heights: [Int: CGFloat] = [:]
    var dragging: Int?
    var translation: CGFloat = 0
    /// After a drop: the offsets stay until the data is reordered (a row's index changes).
    var dropped = false
    @ObservationIgnored var onMove: (Int, Int) -> Void = { _, _ in }

    /// Where the lifted row would go: past half of each row it is dragged over.
    func target() -> Int {
        guard let from = dragging else { return 0 }
        var to = from
        var acc: CGFloat = 0
        if translation > 0 {
            var j = from + 1
            while let h = heights[j], translation > acc + h / 2 { to = j; acc += h; j += 1 }
        } else {
            var j = from - 1
            while j >= 0, let h = heights[j], -translation > acc + h / 2 { to = j; acc += h; j -= 1 }
        }
        return to
    }

    /// How far row `i` moves to make room.
    func shift(_ i: Int) -> CGFloat {
        guard let from = dragging, i != from, let h = heights[from] else { return 0 }
        let to = target()
        if from < to, i > from, i <= to { return -h }
        if from > to, i >= to, i < from { return h }
        return 0
    }

    func reset() {
        dragging = nil
        translation = 0
        dropped = false
    }
}

extension EnvironmentValues {
    @Entry var rnReorder: RNReorderState? = nil
}

public extension View {
    /// A row of a list with `on_reorder` (generated): long press (0.18 s) and drag to move it.
    func rnReorderRow(_ index: Int) -> some View { modifier(RNReorderRow(index: index)) }
}

private struct RNReorderRow: ViewModifier {
    let index: Int
    @Environment(\.rnReorder) private var state

    func body(content: Content) -> some View {
        if let state {
            let lifted = state.dragging == index
            content
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { state.heights[index] = $0 }
                .scaleEffect(lifted ? 1.02 : 1)
                .shadow(color: .black.opacity(lifted ? 0.15 : 0), radius: 8, y: 4)
                .offset(y: lifted ? state.translation : state.shift(index))
                .animation(lifted ? nil : .easeInOut(duration: 0.2), value: state.shift(index))
                .zIndex(lifted ? 1 : 0)
                // A UIKit long press: until it is recognized, taps on the row and its buttons stay
                // theirs (a SwiftUI high-priority gesture took them on iOS 26); moving first (a
                // scroll) fails it.
                .gesture(RNReorderPress(state: state, index: index))
                .onChange(of: index) { _, _ in
                    // Reordered data: rows are in their new places.
                    if state.dropped {
                        var t = Transaction()
                        t.disablesAnimations = true
                        withTransaction(t) { state.reset() }
                    }
                }
        } else {
            content
        }
    }
}

/// Long press (0.18 s), then drag: lifts row `index` and drops it where `state.target()` says.
private struct RNReorderPress: UIGestureRecognizerRepresentable {
    let state: RNReorderState
    let index: Int

    final class Coordinator { var startY: CGFloat = 0 }

    func makeCoordinator(converter: CoordinateSpaceConverter) -> Coordinator { Coordinator() }

    func makeUIGestureRecognizer(context: Context) -> UILongPressGestureRecognizer {
        let g = UILongPressGestureRecognizer()
        g.minimumPressDuration = 0.18
        return g
    }

    func handleUIGestureRecognizerAction(_ g: UILongPressGestureRecognizer, context: Context) {
        let y = context.converter.location(in: .global).y
        switch g.state {
        case .began:
            guard state.dragging == nil else { return }
            context.coordinator.startY = y
            state.dragging = index
            state.translation = 0
        case .changed:
            guard state.dragging == index else { return }
            state.translation = y - context.coordinator.startY
        case .ended, .cancelled, .failed:
            guard state.dragging == index else { return }
            let to = g.state == .ended ? state.target() : index
            if to == index {
                withAnimation(.easeInOut(duration: 0.2)) { state.reset() }
            } else {
                state.dropped = true
                state.onMove(index, to)
                // The data comes back reordered; if it does not, the rows return.
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
                    if state.dropped { withAnimation(.easeInOut(duration: 0.2)) { state.reset() } }
                }
            }
        default:
            break
        }
    }
}
