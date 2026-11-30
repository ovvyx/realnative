import SwiftUI

/// Lazily built rows in a scroll view: `LazyVStack` / `LazyHStack` inside
/// `RNScroll`, so pull to refresh and the scroll behavior are the scroll view's.
public struct RNList<Rows: View, Header: View, Footer: View, Empty: View>: View {
    let horizontal: Bool
    /// The first row at the bottom (trailing edge when horizontal): the scroll view is mirrored and
    /// each item mirrored back (`rnListItem`), as other platforms' inverted lists do.
    let inverted: Bool
    let indicators: Bool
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
    let rows: Rows
    let header: Header
    let footer: Footer
    let empty: Empty

    /// Content length (points) `on_end_reached` last fired for: once per length.
    @State private var firedFor: Double = -1
    @State private var reorder = RNReorderState()

    public init(horizontal: Bool = false, inverted: Bool = false, indicators: Bool = true, contentPadding: EdgeInsets? = nil,
                refreshing: Bool = false, refreshTint: UInt32? = nil, onRefresh: (() -> Void)? = nil,
                isEmpty: Bool, endThreshold: Double = 0.5, onEndReached: (() -> Void)? = nil,
                onReorder: ((RNReorderMove) -> Void)? = nil,
                keyboardPersistTaps: Bool = false, keyboardDismiss: RNKeyboardDismiss = .none,
                @ViewBuilder rows: () -> Rows,
                @ViewBuilder header: () -> Header,
                @ViewBuilder footer: () -> Footer,
                @ViewBuilder empty: () -> Empty) {
        self.horizontal = horizontal
        self.inverted = inverted
        self.indicators = indicators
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
        self.rows = rows()
        self.header = header()
        self.footer = footer()
        self.empty = empty()
    }

    public var body: some View {
        let check: ((RNScrollMetrics) -> Void)? = onEndReached == nil ? nil : { m in endCheck(m) }
        RNScroll(horizontal: horizontal, indicators: indicators, enabled: reorder.dragging == nil,
                 refreshing: refreshing, refreshTint: refreshTint, onRefresh: onRefresh,
                 throttleMs: 50, keyboardPersistTaps: keyboardPersistTaps, keyboardDismiss: keyboardDismiss,
                 onScroll: check, onContentSizeChange: check) {
            Group {
                if horizontal {
                    LazyHStack(alignment: .top, spacing: 0) { items }
                } else {
                    LazyVStack(alignment: .leading, spacing: 0) { items }
                }
            }
            .padding(contentPadding ?? EdgeInsets())
            .environment(\.rnReorder, onReorder == nil ? nil : reorder)
            .onAppear { reorder.onMove = { from, to in onReorder?(RNReorderMove(from: Int64(from), to: Int64(to))) } }
        }
        .scaleEffect(x: inverted && horizontal ? -1 : 1, y: inverted && !horizontal ? -1 : 1)
    }

    @ViewBuilder private var items: some View {
        header
        if isEmpty { empty } else { rows }
        footer
    }

    private func endCheck(_ m: RNScrollMetrics) {
        let length = horizontal ? m.contentWidth : m.contentHeight
        let visible = horizontal ? m.viewportWidth : m.viewportHeight
        let offset = horizontal ? m.x : m.y
        guard length > 0, visible > 0, length != firedFor else { return }
        if length - (offset + visible) <= endThreshold * visible {
            firedFor = length
            onEndReached?()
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
