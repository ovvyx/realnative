import SwiftUI

/// `plain_frame(content)` (app-ui): a native container that only places its content, which gets
/// the size it asks for. Twin of `PlainFrameView` in `native/android/views/PlainFrame.kt`.
struct PlainFrameView<Content: View>: View {
    let content: Content

    init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }

    var body: some View { content }
}
