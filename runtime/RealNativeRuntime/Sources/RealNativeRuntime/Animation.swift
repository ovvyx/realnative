import SwiftUI
import UIKit

/// Animations (ADR-0008): explicit curves and springs with the same parameters as the Compose
/// runtime. Reduce Motion turns them off (changes apply at once).
@MainActor public enum RNAnim {
    static var reduced: Bool { UIAccessibility.isReduceMotionEnabled }

    public static func linear(_ ms: Double) -> Animation? { reduced ? nil : .linear(duration: ms / 1000) }
    public static func easeIn(_ ms: Double) -> Animation? { reduced ? nil : .timingCurve(0.42, 0, 1, 1, duration: ms / 1000) }
    public static func easeOut(_ ms: Double) -> Animation? { reduced ? nil : .timingCurve(0, 0, 0.58, 1, duration: ms / 1000) }
    public static func easeInOut(_ ms: Double) -> Animation? { reduced ? nil : .timingCurve(0.42, 0, 0.58, 1, duration: ms / 1000) }
    /// `response`: period of the undamped spring in seconds; `damping`: fraction of critical damping.
    public static func spring(_ response: Double, _ damping: Double) -> Animation? {
        reduced ? nil : .spring(response: response, dampingFraction: damping, blendDuration: 0)
    }
}

public enum RNTransitionKind: Sendable { case fade, scale, slideTop, slideBottom, slideLeading, slideTrailing }

/// The transition of a `show_if(..)` view, carrying its own animation (so it animates whatever
/// changed the condition: an event, visual state, a new view model).
public func rnTransition(_ kind: RNTransitionKind, _ animation: Animation?) -> AnyTransition {
    let t: AnyTransition = switch kind {
    case .fade: .opacity
    case .scale: .scale
    case .slideTop: .move(edge: .top)
    case .slideBottom: .move(edge: .bottom)
    case .slideLeading: .move(edge: .leading)
    case .slideTrailing: .move(edge: .trailing)
    }
    return t.animation(animation)
}

extension View {
    /// Scale, rotation (degrees), opacity and offset: visual only, the layout keeps its box.
    /// Applied outside every box layer.
    public func rnTransform(scale: CGFloat = 1, rotate: Double = 0, opacity: Double = 1, x: CGFloat = 0, y: CGFloat = 0) -> some View {
        modifier(RNTransformModifier(scale: scale, rotate: rotate, opacity: opacity, x: x, y: y))
    }
}

public struct RNTransformModifier: ViewModifier {
    var scale: CGFloat, rotate: Double, opacity: Double, x: CGFloat, y: CGFloat

    public func body(content: Content) -> some View {
        content.scaleEffect(scale)
            .rotationEffect(.degrees(rotate))
            .opacity(opacity)
            .offset(x: x, y: y)
    }
}

/// Repeating effects, the same formulas as `RNLoop` in Animation.kt.
public enum RNLoop {
    /// Ease in-out (quadratic) of `x` in 0...1.
    static func ease(_ x: Double) -> Double { x < 0.5 ? 2 * x * x : 1 - pow(-2 * x + 2, 2) / 2 }

    /// `pulse_when`: 1 → `scale` → 1 every 2 × `half` ms, `t` ms after the start.
    public static func pulse(_ t: Double, scale: Double, half: Double) -> Double {
        let p = t.truncatingRemainder(dividingBy: 2 * half) / half
        return 1 + (scale - 1) * ease(p <= 1 ? p : 2 - p)
    }
}

public extension View {
    /// `pulse_when(cond, scale, half_period_ms)`.
    func rnPulse(_ on: Bool, scale: Double, halfPeriod: Double) -> some View {
        modifier(RNPulse(on: on, scale: scale, opacity: 1, half: halfPeriod))
    }

    /// `pulse_opacity_when(cond, opacity, half_period_ms)`.
    func rnPulse(_ on: Bool, opacity: Double, halfPeriod: Double) -> some View {
        modifier(RNPulse(on: on, scale: 1, opacity: opacity, half: halfPeriod))
    }
}

/// Grows and shrinks (or fades and returns) while `on`, frame by frame from the formula, then
/// settles at 1 in 300 ms.
private struct RNPulse: ViewModifier {
    let on: Bool
    let scale: Double
    let opacity: Double
    let half: Double
    @State private var since = Date()
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        let running = on && !reduceMotion
        TimelineView(.animation(paused: !running)) { ctx in
            let t = ctx.date.timeIntervalSince(since) * 1000
            content
                .scaleEffect(running ? RNLoop.pulse(max(t, 0), scale: scale, half: half) : 1)
                .opacity(running ? RNLoop.pulse(max(t, 0), scale: opacity, half: half) : 1)
        }
        .animation(.easeOut(duration: 0.3), value: running)
        .onChange(of: running, initial: true) { _, now in if now { since = Date() } }
    }
}

