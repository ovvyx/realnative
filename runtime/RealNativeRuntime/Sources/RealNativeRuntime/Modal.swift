import SwiftUI

/// One modal at a time. UIKit ignores a presentation started while another one is still being
/// dismissed, and a second full-screen cover over one already shown (several screens with the same
/// modal: a reward shown by the deck and by the progress tab) crashes on devices. A modal waits
/// until the shown one is dismissed.
@MainActor
enum RNModalCenter {
    /// Shown or being dismissed.
    static var busy = 0
    /// Waiting presentations; each returns whether it presented (it may no longer be wanted).
    static var waiting: [() -> Bool] = []

    static func whenFree(_ present: @escaping () -> Bool) {
        if busy == 0 {
            if present() { busy += 1 }
        } else {
            waiting.append(present)
        }
    }

    /// The shown modal is gone: the next waiting one that is still wanted is presented.
    static func didDismiss() {
        busy = max(0, busy - 1)
        while busy == 0, !waiting.isEmpty {
            if waiting.removeFirst()() { busy += 1 }
        }
    }
}

/// `modal(cond, view, on_dismiss)`: `content` over the whole screen, tab bar included, while
/// `presented` (a transparent, unanimated modal). The content draws its own backdrop; a system
/// dismissal (VoiceOver escape) runs `onDismiss`, which clears the flag in app logic. Placed in the
/// layout as an empty view.
public struct RNModal<Content: View>: View {
    let presented: Bool
    let onDismiss: () -> Void
    let content: Content
    /// What is on screen: follows `presented`, after any other modal's dismissal.
    @State private var shown = false
    @State private var wanted = false
    /// The screen holding the modal is in the window (not a hidden tab, not under a pushed screen):
    /// only then it presents.
    @State private var visible = false
    @State private var requested = false
    /// The anchor's UIKit view, checked again when a waiting presentation's turn comes.
    @State private var anchor = RNAnchor()

    public init(presented: Bool, onDismiss: @escaping () -> Void, @ViewBuilder content: () -> Content) {
        self.presented = presented
        self.onDismiss = onDismiss
        self.content = content()
    }

    public var body: some View {
        Color.clear
            .frame(width: 0, height: 0)
            .accessibilityHidden(true)
            // In the window: a hidden tab's or a covered screen's views are not (SwiftUI's
            // onAppear / onDisappear do not follow tab switches on iOS 26).
            .background(RNWindowProbe(anchor: anchor) { inWindow in
                visible = inWindow
                if inWindow { request() }
            })
            .onChange(of: presented, initial: true) { _, on in
                wanted = on
                if on {
                    request()
                } else if shown {
                    shown = false
                }
            }
            .fullScreenCover(
                isPresented: Binding(
                    get: { shown },
                    set: { on in
                        guard !on, shown else { return }
                        shown = false
                        onDismiss()
                    }
                ),
                onDismiss: { RNModalCenter.didDismiss() }
            ) {
                content
                    // The presenter's transaction (no animation, below) reaches the content too: its
                    // own animations (a sheet sliding up, a backdrop fading in) are allowed again.
                    .transaction { $0.disablesAnimations = false }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    // Over the whole screen, but above the keyboard: a sheet's text field stays in
                    // view while typing.
                    .ignoresSafeArea(.container)
                    .presentationBackground(.clear)
                    .accessibilityAction(.escape) { onDismiss() }
            }
            // Shown and hidden at once, with no slide.
            .transaction { $0.disablesAnimations = true }
    }

    /// Asks to be shown once, while wanted and visible, when no other modal is up.
    private func request() {
        guard wanted, visible, !shown, !requested, anchor.showing else { return }
        requested = true
        RNModalCenter.whenFree {
            requested = false
            // Its turn may come much later: a hidden tab (still in the window on iOS 26, its
            // `presented` no longer updated) must not present.
            guard wanted, visible, !shown, anchor.showing else { return false }
            shown = true
            return true
        }
    }
}

/// The UIKit view under a modal's anchor: whether it is on screen now.
@MainActor
final class RNAnchor {
    weak var view: UIView?

    /// In a window, and neither it nor any view above it hidden or transparent (a hidden tab).
    var showing: Bool {
        guard let v = view, v.window != nil else { return false }
        var cur: UIView? = v
        while let c = cur {
            if c.isHidden || c.alpha < 0.01 { return false }
            cur = c.superview
        }
        return true
    }
}

/// Reports whether its view is in a window (`didMoveToWindow`).
private struct RNWindowProbe: UIViewRepresentable {
    let anchor: RNAnchor
    let changed: (Bool) -> Void

    final class Probe: UIView {
        var changed: ((Bool) -> Void)?
        override func didMoveToWindow() {
            super.didMoveToWindow()
            let inWindow = window != nil
            // After this layout pass: state changes during it are not allowed.
            DispatchQueue.main.async { [weak self] in self?.changed?(inWindow) }
        }
    }

    func makeUIView(context: Context) -> Probe {
        let v = Probe()
        v.isUserInteractionEnabled = false
        v.changed = changed
        anchor.view = v
        return v
    }

    func updateUIView(_ v: Probe, context: Context) {
        v.changed = changed
        anchor.view = v
    }
}
