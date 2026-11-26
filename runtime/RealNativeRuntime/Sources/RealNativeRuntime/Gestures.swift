import SwiftUI

/// The way the finger moves.
public enum RNSwipe: Hashable, Sendable { case left, right, up, down }

extension View {
    /// Double tap and swipes (`on_double_tap`, `on_swipe`).
    public func rnGestures(doubleTap: (@MainActor () -> Void)? = nil,
                           swipes: [RNSwipe: @MainActor () -> Void] = [:]) -> some View {
        modifier(RNGestures(doubleTap: doubleTap, swipes: swipes))
    }
}

/// Thresholds shared with Android (`Gestures.kt`), in points.
enum RNSwipeLimits {
    /// A swipe: moved at least this far in its main direction…
    static let distance: CGFloat = 50
    /// …or flung (the predicted end at least this far).
    static let fling: CGFloat = 200
}

struct RNGestures: ViewModifier {
    let doubleTap: (@MainActor () -> Void)?
    let swipes: [RNSwipe: @MainActor () -> Void]

    func body(content: Content) -> some View {
        content
            .modifier(RNDoubleTap(action: doubleTap))
            .simultaneousGesture(dragGesture, including: swipes.isEmpty ? .subviews : .all)
            .accessibilityActions {
                ForEach([RNSwipe.left, .right, .up, .down].filter { swipes[$0] != nil }, id: \.self) { d in
                    Button(Self.name(d)) { swipes[d]?() }
                }
            }
    }

    static func name(_ d: RNSwipe) -> String {
        switch d { case .left: "Swipe left"; case .right: "Swipe right"; case .up: "Swipe up"; case .down: "Swipe down" }
    }

    private var dragGesture: some Gesture {
        DragGesture(minimumDistance: 15)
            .onEnded { v in
                let (w, h) = (v.translation.width, v.translation.height)
                let (pw, ph) = (v.predictedEndTranslation.width, v.predictedEndTranslation.height)
                let dir: RNSwipe?
                if abs(w) > abs(h) {
                    dir = (w > RNSwipeLimits.distance || pw > RNSwipeLimits.fling) ? .right
                        : (w < -RNSwipeLimits.distance || pw < -RNSwipeLimits.fling) ? .left : nil
                } else {
                    dir = (h > RNSwipeLimits.distance || ph > RNSwipeLimits.fling) ? .down
                        : (h < -RNSwipeLimits.distance || ph < -RNSwipeLimits.fling) ? .up : nil
                }
                if let dir { swipes[dir]?() }
            }
    }
}

private struct RNDoubleTap: ViewModifier {
    let action: (@MainActor () -> Void)?
    func body(content: Content) -> some View {
        if let action {
            content.onTapGesture(count: 2) { action() }
        } else {
            content
        }
    }
}
