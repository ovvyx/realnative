import RealNativeRuntime
import SwiftUI

/// `checkbox(value, label, on_change)` of the `forms` module: a square box (SF Symbols) with its
/// label; the whole row toggles it. A `Toggle`, so VoiceOver reads the label and the state in the
/// system's words. Twin of `CheckboxView` in `views/android/Checkbox.kt`.
struct CheckboxView: View {
    let value: Bool
    let label: String
    let onChange: (Bool) -> Void

    var body: some View {
        Toggle(isOn: Binding(get: { value }, set: { onChange($0) })) { RNText(label) }
            .toggleStyle(CheckboxStyle())
    }
}

private struct CheckboxStyle: ToggleStyle {
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        Button { configuration.isOn.toggle() } label: {
            HStack(spacing: 12) {
                Image(systemName: configuration.isOn ? "checkmark.square.fill" : "square")
                    .font(.system(size: 22))
                    .foregroundStyle(configuration.isOn ? AnyShapeStyle(.tint) : AnyShapeStyle(RNColor.placeholder))
                configuration.label
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .opacity(enabled ? 1 : 0.4)
    }
}
