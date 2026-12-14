import RealNativeRuntime
import SwiftUI

/// `select(options, selected, placeholder, on_change)` of the `forms` module: a field with the
/// chosen option (or the placeholder) and a chevron, opening the system menu of options with a
/// check at the chosen one. Takes the width offered. Twin of `SelectView` in
/// `views/android/Select.kt`.
struct SelectView: View {
    let options: [String]
    let selected: String
    let placeholder: String
    let onChange: (String) -> Void
    @Environment(\.isEnabled) private var enabled

    var body: some View {
        let chosen = options.contains(selected)
        Menu {
            Picker("", selection: Binding(get: { selected }, set: { onChange($0) })) {
                ForEach(options, id: \.self) { Text($0).tag($0) }
            }
        } label: {
            HStack(spacing: 8) {
                RNText(chosen ? selected : placeholder, color: chosen ? RNColor.text : RNColor.placeholder, maxLines: 1)
                Spacer(minLength: 0)
                Image(systemName: "chevron.up.chevron.down")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(RNColor.placeholder)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .background(RoundedRectangle(cornerRadius: 10).strokeBorder(RNColor.border))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .frame(maxWidth: .infinity)
        .opacity(enabled ? 1 : 0.4)
        .accessibilityLabel(chosen ? selected : placeholder)
    }
}
