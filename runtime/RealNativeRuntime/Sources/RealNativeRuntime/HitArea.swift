// Touch areas: `hit_slop` / `hit_shape` from Rust. Same geometry as HitArea.kt (runtime/android).
//
// SwiftUI `Button` reacts to its whole frame, not to a non-rectangular `contentShape` (verified by
// the counter UI test), and touches outside a view's frame need the frame to grow. So:
// - the control's frame is the touch box: its label is padded by the expansion and the control gets
//   the same negative padding outside, which leaves layout and drawing unchanged;
// - touches go to an invisible `Button` in an overlay: a system button lets an enclosing
//   scroll view take a drag that starts on it (a custom `DragGesture` or `LongPressGesture` blocked
//   scrolling — showcase UI test). Its action runs only if the tap location, reported by a
//   simultaneous `SpatialTapGesture`, passes the same hit test as Android (`RNTouch.contains`);
// - for accessibility the whole control is represented by one plain `Button` with the label as its
//   content (`accessibilityRepresentation`): role, label, activation and disabled state.
import SwiftUI

/// Minimum touch target on both platforms (≥ Apple's 44 pt, = Material's 48 dp).
public enum RNTouch {
    public static let minSize: CGFloat = 48

    /// Growth of the touch box on each side: `slop`, and at least up to `minSize`.
    public static func expansion(width: CGFloat, height: CGFloat, slop: CGFloat) -> (dx: CGFloat, dy: CGFloat) {
        (max(slop, (minSize - width) / 2, 0), max(slop, (minSize - height) / 2, 0))
    }
}

public extension RNTouch {
    /// Whether (x, y) — relative to the view's top-left — is inside the touch area. Mirrors `rnInHitArea` (Kotlin).
    static func contains(x: CGFloat, y: CGFloat, width w0: CGFloat, height h0: CGFloat, slop: CGFloat, shape: RNHitShape) -> Bool {
        let e = expansion(width: w0, height: h0, slop: slop)
        let l = -e.dx, t = -e.dy, w = w0 + 2 * e.dx, h = h0 + 2 * e.dy
        if x < l || y < t || x > l + w || y > t + h { return false }
        func inRounded(_ r: CGFloat) -> Bool {
            let cx = min(max(x, l + r), l + w - r), cy = min(max(y, t + r), t + h - r)
            return (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r
        }
        switch shape {
        case .rect: return true
        case .circle:
            let nx = (x - (l + w / 2)) / (w / 2), ny = (y - (t + h / 2)) / (h / 2)
            return nx * nx + ny * ny <= 1
        case .capsule: return inRounded(min(w, h) / 2)
        case .roundedRect(let c): return inRounded(min(c + max(e.dx, e.dy), min(w, h) / 2))
        }
    }
}

public enum RNHitShape: Sendable, Equatable {
    case rect, circle, capsule
    case roundedRect(CGFloat)
}

/// Reports the system button's pressed state; draws nothing itself.
struct RNPressReporter: ButtonStyle {
    @Binding var pressed: Bool
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.onChange(of: configuration.isPressed, initial: true) { _, now in pressed = now }
    }
}

/// A control whose frame is its touch area while layout and drawing stay those of `label`.
struct RNTouchArea<Label: View>: View {
    let slop: CGFloat
    let shape: RNHitShape
    let pressedOpacity: Double
    var longPress: (@MainActor () -> Void)? = nil
    let action: @MainActor () -> Void
    let label: Label
    @State private var size: CGSize?
    /// A long press ran: the press that ends it does not run the action.
    @State private var longFired = false
    @State private var pressed = false
    /// Dimmed: while pressed, and a moment after (see `release`).
    @State private var dimmed = false
    @State private var fade = 0
    @State private var lastTap: CGPoint?
    @Environment(\.isEnabled) private var isEnabled

    /// Shows the press for a few frames, then fades back (the feedback of a quick tap, as with the
    /// system's buttons): a later press keeps it.
    private func release() {
        fade += 1
        let mine = fade
        var t = Transaction()
        t.disablesAnimations = true
        withTransaction(t) { dimmed = true }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.06) {
            guard fade == mine, !pressed else { return }
            withAnimation(.easeOut(duration: 0.25)) { dimmed = false }
        }
    }

    var body: some View {
        // Until the first measurement, assume the minimum size so the first touch already works.
        let s = size ?? CGSize(width: 0, height: 0)
        let e = RNTouch.expansion(width: s.width, height: s.height, slop: slop)
        let inside = { (p: CGPoint) in
            RNTouch.contains(x: p.x - e.dx, y: p.y - e.dy, width: s.width, height: s.height, slop: slop, shape: shape)
        }
        label
            .onGeometryChange(for: CGSize.self) { $0.size } action: { size = $0 }
            .compositingGroup()
            .opacity(dimmed && isEnabled ? pressedOpacity : 1)
            .onChange(of: pressed) { _, now in
                if now {
                    fade += 1
                    var t = Transaction()
                    t.disablesAnimations = true
                    withTransaction(t) { dimmed = true }
                } else {
                    release()
                }
            }
            .padding(EdgeInsets(top: e.dy, leading: e.dx, bottom: e.dy, trailing: e.dx))
            .overlay {
                // A real `Button` resolves press vs. scroll like any system control (a drag that
                // starts on it scrolls) and reports `isPressed`. It reacts to its whole rectangle, so
                // the action runs only when the tap location, reported by a simultaneous spatial tap,
                // is inside the touch shape. Both end on the same touch-up; the check runs after both.
                Button {
                    // A quick tap in a scroll view can begin and end within one update, so the press
                    // was never drawn: the tap itself shows it too.
                    if isEnabled { release() }
                    DispatchQueue.main.async {
                        if longFired {
                            longFired = false
                        } else if isEnabled, let p = lastTap, inside(p) {
                            action()
                        }
                        lastTap = nil
                    }
                } label: {
                    Color.clear.contentShape(RNTouchShape(insetX: e.dx, insetY: e.dy, shape: shape))
                }
                .buttonStyle(RNPressReporter(pressed: $pressed))
                .simultaneousGesture(SpatialTapGesture().onEnded { lastTap = $0.location })
                .simultaneousGesture(
                    LongPressGesture(minimumDuration: 0.5).onEnded { _ in
                        guard isEnabled, let longPress else { return }
                        longFired = true
                        longPress()
                    },
                    including: longPress == nil ? .subviews : .all
                )
            }
        .padding(EdgeInsets(top: -e.dy, leading: -e.dx, bottom: -e.dy, trailing: -e.dx))
        // VoiceOver, Voice Control and UI tests see one plain button with the label as its content,
        // at the visible box, with the disabled state from the environment.
        .accessibilityRepresentation {
            Button(action: action) { label }
        }
        .modifier(RNLongPressAction(longPress: longPress))
    }
}

/// The touch area as a shape in the expanded box (the box grown by `insetX`/`insetY` on each side):
/// the same geometry as `RNTouch.contains`.
struct RNTouchShape: Shape {
    let insetX: CGFloat
    let insetY: CGFloat
    let shape: RNHitShape

    func path(in r: CGRect) -> Path {
        switch shape {
        case .rect: return Path(r)
        case .circle: return Path(ellipseIn: r)
        case .capsule:
            return Path(roundedRect: r, cornerRadius: min(r.width, r.height) / 2, style: .circular)
        case .roundedRect(let c):
            let radius = min(c + max(insetX, insetY), min(r.width, r.height) / 2)
            return Path(roundedRect: r, cornerRadius: radius, style: .circular)
        }
    }
}

/// VoiceOver / Voice Control: a long press is a custom action of the button.
private struct RNLongPressAction: ViewModifier {
    let longPress: (@MainActor () -> Void)?
    func body(content: Content) -> some View {
        if let longPress {
            content.accessibilityAction(named: Text("Long press")) { longPress() }
        } else {
            content
        }
    }
}
