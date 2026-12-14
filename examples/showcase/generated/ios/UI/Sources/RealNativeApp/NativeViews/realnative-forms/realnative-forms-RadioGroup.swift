import RealNativeRuntime
import SwiftUI

/// `radio_group(options, selected, on_change)` of the `forms` module: one row per option with a
/// radio mark (SF Symbols); the whole row selects it. VoiceOver reads each row as a button,
/// selected or not. Twin of `RadioGroupView` in `views/android/RadioGroup.kt`.
struct RadioGroupView: View {
    let options: [String]
    let selected: String
    let onChange: (String) -> Void
    @Environment(\.isEnabled) private var enabled

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                let on = option == selected
                Button { if !on { onChange(option) } } label: {
                    HStack(spacing: 12) {
                        Image(systemName: on ? "largecircle.fill.circle" : "circle")
                            .font(.system(size: 22))
                            .foregroundStyle(on ? AnyShapeStyle(.tint) : AnyShapeStyle(RNColor.placeholder))
                            .accessibilityHidden(true)
                        RNText(option)
                        Spacer(minLength: 0)
                    }
                    .padding(.vertical, 10)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .opacity(enabled ? 1 : 0.4)
    }
}
