//! Error and crash reports to Sentry with the platforms' own SDKs (sentry-cocoa, sentry-android
//! with NDK): crashes of the app (also in Rust code) are caught by the SDKs; app logic reports the
//! errors it handled, and Rust panics are reported with their message and backtrace.
use realnative::rn;
use std::fmt::Display;

uniffi::setup_scaffolding!();

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Debug,
    Info,
    Warning,
    Error,
    Fatal,
}

/// App-scoped: the host creates the adapter at launch (it starts the SDK with the DSN).
#[rn::platform]
pub trait ErrorReports: Send + Sync {
    /// An error app logic handled and wants to know about: its type and text.
    fn capture_error(&self, kind: String, message: String);
    fn capture_message(&self, message: String, level: Level);
    /// A step before a later report (a screen, a request), shown with it.
    fn add_breadcrumb(&self, category: String, message: String);
    /// The signed-in user's id for later reports; `None` after signing out.
    fn set_user(&self, id: Option<String>);
    fn set_tag(&self, key: String, value: String);
    /// A Rust panic: its message with the place, and the backtrace. Sent before the panic goes on.
    fn capture_panic(&self, message: String, backtrace: String);
}

/// Reports an error app logic handled (`Err(e) => sentry::capture_error(&e)`), if reports are on.
pub fn capture_error<E: Display + ?Sized>(e: &E) {
    if let Some(r) = error_reports() {
        r.capture_error(std::any::type_name::<E>().rsplit("::").next().unwrap_or("Error").into(), e.to_string());
    }
}

pub fn capture_message(message: impl Into<String>, level: Level) {
    if let Some(r) = error_reports() {
        r.capture_message(message.into(), level);
    }
}

pub fn add_breadcrumb(category: impl Into<String>, message: impl Into<String>) {
    if let Some(r) = error_reports() {
        r.add_breadcrumb(category.into(), message.into());
    }
}

pub fn set_user(id: Option<String>) {
    if let Some(r) = error_reports() {
        r.set_user(id);
    }
}

pub fn set_tag(key: impl Into<String>, value: impl Into<String>) {
    if let Some(r) = error_reports() {
        r.set_tag(key.into(), value.into());
    }
}

/// Reports Rust panics from now on (the adapters call it when they start); the previous hook still
/// runs. Once per process.
#[uniffi::export]
pub fn report_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if let Some(r) = error_reports() {
                let (message, backtrace) = describe(info);
                r.capture_panic(message, backtrace);
            }
            previous(info);
        }));
    });
}

fn describe(info: &std::panic::PanicHookInfo<'_>) -> (String, String) {
    let text = info
        .payload()
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic".into());
    let place = info.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default();
    (format!("{text}{place}"), std::backtrace::Backtrace::force_capture().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Recorder(Mutex<Vec<String>>);
    impl ErrorReports for Recorder {
        fn capture_error(&self, kind: String, message: String) {
            self.0.lock().unwrap().push(format!("error {kind}: {message}"));
        }
        fn capture_message(&self, message: String, level: Level) {
            self.0.lock().unwrap().push(format!("{level:?} {message}"));
        }
        fn add_breadcrumb(&self, _: String, _: String) {}
        fn set_user(&self, _: Option<String>) {}
        fn set_tag(&self, _: String, _: String) {}
        fn capture_panic(&self, message: String, backtrace: String) {
            assert!(!backtrace.is_empty());
            self.0.lock().unwrap().push(format!("panic {message}"));
        }
    }

    #[test]
    fn errors_and_panics_reach_the_reporter() {
        let r = Arc::new(Recorder::default());
        install_error_reports(r.clone());
        capture_error(&std::fmt::Error);
        report_panics();
        let line = line!() + 1;
        let _ = std::panic::catch_unwind(|| panic!("boom {}", 7));
        let seen = r.0.lock().unwrap().clone();
        assert_eq!(seen[0], "error Error: an error occurred when formatting an argument");
        assert_eq!(seen[1], format!("panic boom 7 at {}:{line}", file!()));
    }
}
