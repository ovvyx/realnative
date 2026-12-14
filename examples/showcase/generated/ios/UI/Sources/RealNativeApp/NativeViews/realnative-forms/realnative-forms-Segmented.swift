import SwiftUI

/// `segmented(options, selected, on_change)` of the `forms` module: the system segmented
/// control, the width offered. `.tint(..)` does not color it (UIKit draws it). Twin of
/// `SegmentedView` in `views/android/Segmented.kt`.
struct SegmentedView: View {
    let options: [String]
    let selected: String
    let onChange: (String) -> Void

    var body: some View {
        Picker("", selection: Binding(get: { selected }, set: { onChange($0) })) {
            ForEach(options, id: \.self) { Text($0).tag($0) }
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .frame(maxWidth: .infinity)
    }
}
