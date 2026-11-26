//! Platform contract: the system clipboard (`UIPasteboard` on iOS, `ClipboardManager` on Android).
use realnative::rn;

uniffi::setup_scaffolding!();

#[rn::platform]
pub trait Clipboard: Send + Sync {
    /// Puts plain text on the clipboard.
    fn set_text(&self, text: String);
    /// The clipboard's plain text, if it holds text. Reading may show the system's paste notice.
    fn text(&self) -> Option<String>;
}
