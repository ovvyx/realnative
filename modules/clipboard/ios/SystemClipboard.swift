// Adapter: Clipboard contract → UIPasteboard.general.
import UIKit

public final class SystemClipboard: Clipboard, @unchecked Sendable {
    public init() {}

    public func setText(text: String) {
        UIPasteboard.general.string = text
    }

    public func text() -> String? {
        UIPasteboard.general.hasStrings ? UIPasteboard.general.string : nil
    }
}
