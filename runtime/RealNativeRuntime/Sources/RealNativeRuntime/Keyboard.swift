import SwiftUI
import UIKit

/// When a scroll view hides the keyboard while it is dragged.
public enum RNKeyboardDismiss: Sendable {
    /// Dragging leaves the keyboard up.
    case none
    /// The keyboard goes when a drag begins.
    case onDrag
    /// The keyboard follows the finger down and goes when dragged off (iOS; Android: `onDrag`).
    case interactive
}

/// Ends editing in the window: the focused text field gives up focus and the keyboard goes.
@MainActor public func rnDismissKeyboard() {
    UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
}

/// The text fields being edited (focused) now, and whether the keyboard is on screen: scroll views
/// take taps for hiding the keyboard only meanwhile, so a pressable around one keeps its taps.
@MainActor @Observable final class RNEditing {
    static let shared = RNEditing()
    private var fields: Set<UUID> = []
    private var keyboardShown = false
    var active: Bool { !fields.isEmpty || keyboardShown }

    private init() {
        let center = NotificationCenter.default
        center.addObserver(forName: UIResponder.keyboardWillShowNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { RNEditing.shared.keyboardShown = true }
        }
        center.addObserver(forName: UIResponder.keyboardWillHideNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { RNEditing.shared.keyboardShown = false }
        }
    }

    func set(_ id: UUID, _ editing: Bool) {
        if editing { fields.insert(id) } else { fields.remove(id) }
    }
}

extension View {
    /// The keyboard behavior of a scroll view: while editing, a tap that no button, pressable or text
    /// field inside takes hides the keyboard (unless `persistTaps`); dragging hides it as `dismiss`
    /// says. Not editing, taps go on to the views around the scroll view.
    @ViewBuilder func rnScrollKeyboard(persistTaps: Bool, dismiss: RNKeyboardDismiss) -> some View {
        let dragging = scrollDismissesKeyboard(
            dismiss == .onDrag ? .immediately : dismiss == .interactive ? .interactively : .never)
        if persistTaps {
            dragging
        } else {
            dragging.modifier(RNTapHidesKeyboard())
        }
    }
}

private struct RNTapHidesKeyboard: ViewModifier {
    private var editing = RNEditing.shared

    func body(content: Content) -> some View {
        // A parent's tap gesture: the views inside with their own taps get theirs first. `.subviews`
        // while not editing: this gesture is off and the scroll view's taps reach its parents.
        content
            .contentShape(Rectangle())
            .gesture(TapGesture().onEnded { rnDismissKeyboard() }, including: editing.active ? .all : .subviews)
    }
}
