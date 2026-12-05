import SwiftUI

/// `flip_card(flipped, front, back)` of the `cards` module: two faces of one card turned around the
/// vertical axis in 300 ms. Only the face shown takes touches and is read by VoiceOver. Both faces
/// take the card's size. Twin of `FlipCardView` in `views/android/FlipCard.kt`.
struct FlipCardView<Front: View, Back: View>: View {
    let flipped: Bool
    let front: Front
    let back: Back
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    init(flipped: Bool, @ViewBuilder front: () -> Front, @ViewBuilder back: () -> Back) {
        self.flipped = flipped
        self.front = front()
        self.back = back()
    }

    var body: some View {
        let angle: Double = flipped ? 180 : 0
        ZStack {
            front
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .modifier(FlipCardFace(angle: angle, isBack: false))
                .accessibilityHidden(flipped)
                .allowsHitTesting(!flipped)
            back
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .modifier(FlipCardFace(angle: angle, isBack: true))
                .accessibilityHidden(!flipped)
                .allowsHitTesting(flipped)
        }
        .animation(reduceMotion ? nil : .easeInOut(duration: 0.3), value: flipped)
    }
}

/// One face at the animated angle: shown while it faces the viewer.
private struct FlipCardFace: ViewModifier, Animatable {
    var angle: Double
    let isBack: Bool

    nonisolated var animatableData: Double {
        get { angle }
        set { angle = newValue }
    }

    func body(content: Content) -> some View {
        let visible = isBack ? angle >= 90 : angle < 90
        content
            .rotation3DEffect(.degrees(isBack ? angle - 180 : angle), axis: (x: 0, y: 1, z: 0), perspective: 0.4)
            .opacity(visible ? 1 : 0)
    }
}
