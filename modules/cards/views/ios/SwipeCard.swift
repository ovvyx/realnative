import RealNativeRuntime
import SwiftUI
import UIKit

/// `swipe_card(..)` of the `cards` module: the card follows the finger, tilting up to ±15° and
/// shrinking to 80 % across a width; each stamp fades in while it is dragged to its side (fully shown
/// at a tenth of the width). Let go past a fifth of the width (or flung), it flies off: `onRelease`
/// runs at once, `onLeft` / `onRight` when it is gone. Otherwise it springs back. VoiceOver: the two
/// labels are actions of the pressable inside the card. Twin of `SwipeCardView` in `views/android/SwipeCard.kt`.
struct SwipeCardView<Content: View, Left: View, Right: View>: View {
    let content: Content
    let leftStamp: Left
    let rightStamp: Right
    let leftLabel: String
    let rightLabel: String
    let onLeft: @MainActor () -> Void
    let onRight: @MainActor () -> Void
    let onRelease: @MainActor () -> Void
    let hint: Bool
    @State private var drag: CGSize = .zero
    /// The user touched the card: the hint stops.
    @State private var touched = false
    /// Let go past the limit: flying off, no more drags.
    @State private var gone = false
    @State private var width: CGFloat = 1
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    init(
        @ViewBuilder content: () -> Content,
        @ViewBuilder leftStamp: () -> Left,
        @ViewBuilder rightStamp: () -> Right,
        leftLabel: String,
        rightLabel: String,
        onLeft: @escaping @MainActor () -> Void,
        onRight: @escaping @MainActor () -> Void,
        onRelease: @escaping @MainActor () -> Void,
        hint: Bool
    ) {
        self.content = content()
        self.leftStamp = leftStamp()
        self.rightStamp = rightStamp()
        self.leftLabel = leftLabel
        self.rightLabel = rightLabel
        self.onLeft = onLeft
        self.onRight = onRight
        self.onRelease = onRelease
        self.hint = hint
    }

    var body: some View {
        let share = min(max(drag.width / width, -1), 1)
        ZStack {
            content
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                // The answers as actions of the card's button (the pressable inside), which
                // VoiceOver focuses.
                .environment(\.rnInheritedActions, [
                    RNInheritedAction(name: leftLabel) { onLeft() },
                    RNInheritedAction(name: rightLabel) { onRight() },
                ])
            leftStamp
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .opacity(min(max(-share / SwipeCardLimits.reveal, 0), 1))
                .allowsHitTesting(false)
                .accessibilityHidden(true)
            rightStamp
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .opacity(min(max(share / SwipeCardLimits.reveal, 0), 1))
                .allowsHitTesting(false)
                .accessibilityHidden(true)
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = max($0, 1) }
        .rotationEffect(.degrees(Double(share) * SwipeCardLimits.tilt))
        .scaleEffect(1 - abs(share) * SwipeCardLimits.shrink)
        .offset(drag)
        // The drag wins once the finger moved: a short drag that springs back is not also a tap on
        // the card's button. A tap without moving still reaches the button. A vertical drag over
        // text that scrolls (a long back side) is the scroll view's.
        .gesture(SwipeCardPan(changed: dragChanged, ended: dragEnded))
        .task(id: hint) {
            // Right, back, left, back, 600 ms each, a second after the card appears.
            guard hint, !reduceMotion else { return }
            try? await Task.sleep(for: .seconds(1))
            for x in [width * SwipeCardLimits.hint, 0, -width * SwipeCardLimits.hint, 0] {
                guard !touched, !Task.isCancelled else { return }
                withAnimation(.easeInOut(duration: 0.6)) { drag = CGSize(width: x, height: 0) }
                try? await Task.sleep(for: .milliseconds(600))
            }
        }
    }

    private func dragChanged(_ translation: CGSize) {
        guard !gone else { return }
        touched = true
        drag = translation
    }

    private func dragEnded(_ translation: CGSize, _ predicted: CGSize) {
        guard !gone else { return }
        let w = translation.width
        let pw = predicted.width
        let limit = width * SwipeCardLimits.card
        let right = w > limit || pw > SwipeCardLimits.fling
        let left = w < -limit || pw < -SwipeCardLimits.fling
        guard right || left else {
            withAnimation(reduceMotion ? nil : .spring(response: 0.35, dampingFraction: 0.7)) { drag = .zero }
            return
        }
        gone = true
        onRelease()
        // Off screen with a slight vertical drift.
        let out = CGSize(width: (right ? 1.65 : -1.65) * width, height: right ? -50 : 50)
        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.3)) { drag = out } completion: {
            right ? onRight() : onLeft()
            // Without a new key the same view stays: back in place once the new content is in.
            DispatchQueue.main.asyncAfter(deadline: .now() + SwipeCardLimits.returnAfter) {
                var t = Transaction()
                t.disablesAnimations = true
                withTransaction(t) { drag = .zero }
                gone = false
            }
        }
    }
}

/// The card's drag as a UIKit pan: unlike a SwiftUI `DragGesture` it can decline to start, so a
/// vertical drag over a scroll view that has more to show scrolls it instead of moving the card.
private struct SwipeCardPan: UIGestureRecognizerRepresentable {
    let changed: (CGSize) -> Void
    /// (translation, where a fling would carry it)
    let ended: (CGSize, CGSize) -> Void

    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
        let pan = UIPanGestureRecognizer()
        pan.delegate = context.coordinator
        return pan
    }

    func makeCoordinator(converter: CoordinateSpaceConverter) -> Coordinator { Coordinator() }

    func handleUIGestureRecognizerAction(_ pan: UIPanGestureRecognizer, context: Context) {
        let t = pan.translation(in: pan.view)
        let size = CGSize(width: t.x, height: t.y)
        switch pan.state {
        case .changed: changed(size)
        case .ended, .cancelled, .failed:
            // UIScrollView's normal deceleration (0.998 per ms): the distance a fling would travel.
            let v = pan.velocity(in: pan.view)
            let k = 0.998 / (1 - 0.998) / 1000
            ended(size, CGSize(width: t.x + v.x * k, height: t.y + v.y * k))
        default: break
        }
    }

    final class Coordinator: NSObject, UIGestureRecognizerDelegate {
        func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
            guard let pan = g as? UIPanGestureRecognizer, let host = pan.view else { return true }
            let v = pan.velocity(in: host)
            guard abs(v.y) > abs(v.x) else { return true }
            var view = host.hitTest(pan.location(in: host), with: nil)
            while let current = view, current !== host {
                if let scroll = current as? UIScrollView, scroll.isScrollEnabled,
                   scroll.contentSize.height > scroll.bounds.height - scroll.adjustedContentInset.top
                       - scroll.adjustedContentInset.bottom + 1 {
                    return false
                }
                view = current.superview
            }
            return true
        }
    }
}

/// Shared with `SwipeCard.kt`, in points or shares of the card width.
private enum SwipeCardLimits {
    /// Let go this far (a share of the width), the card flies off.
    static let card: CGFloat = 0.2
    /// The stamp is fully shown this far.
    static let reveal: CGFloat = 0.1
    /// A fling: the predicted end of the drag at least this far.
    static let fling: CGFloat = 400
    static let tilt: Double = 15
    static let shrink: CGFloat = 0.2
    static let returnAfter: Double = 0.6
    /// How far the hint sways (the stamps are fully shown there).
    static let hint: CGFloat = 0.1
}
