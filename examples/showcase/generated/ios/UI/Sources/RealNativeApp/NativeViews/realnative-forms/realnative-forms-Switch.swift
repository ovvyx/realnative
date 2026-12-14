import SwiftUI

/// `switch(value, on_change)` of the `forms` module: the system switch, sized by the platform.
/// `.tint(..)` colors it on, `.disabled(..)` greys it out. Twin of `SwitchView` in
/// `views/android/Switch.kt`.
struct SwitchView: View {
    let value: Bool
    let onChange: (Bool) -> Void

    var body: some View {
        Toggle("", isOn: Binding(get: { value }, set: { onChange($0) }))
            .toggleStyle(.switch)
            .labelsHidden()
    }
}
