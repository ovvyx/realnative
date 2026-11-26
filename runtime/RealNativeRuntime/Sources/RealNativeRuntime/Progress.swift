import SwiftUI

/// `progress_bar(value)`: a bar filled to `value` (clamped to 0 ... 1) from the leading edge, its end
/// rounded. Changes move in 500 ms (ease in-out), from empty when it appears. Takes the size it is
/// given (the generated code always sets a height); the track is the box background.
public struct RNProgressBar: View {
    let value: Double
    let tint: Color
    @State private var shown = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    public init(value: Double, tint: Color) {
        self.value = value
        self.tint = tint
    }

    public var body: some View {
        let target = shown ? min(max(value, 0), 1) : 0
        Color.clear.overlay(alignment: .leading) {
            GeometryReader { g in
                Capsule()
                    .fill(tint)
                    .frame(width: g.size.width * target)
                    .animation(reduceMotion ? nil : RNProgressBar.motion, value: target)
            }
        }
        .onAppear { shown = true }
    }

    /// The same curve as the Compose twin.
    static let motion = Animation.timingCurve(0.45, 0, 0.55, 1, duration: 0.5)
}

/// `spinner()`: the system's indeterminate activity indicator (`ProgressView`), 20 pt, in `tint`.
/// VoiceOver reads it as "in progress".
public struct RNSpinner: View {
    let tint: Color

    public init(tint: Color) {
        self.tint = tint
    }

    public var body: some View {
        ProgressView().progressViewStyle(.circular).tint(tint)
    }
}
