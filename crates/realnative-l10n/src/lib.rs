//! Localization of RealNative apps (ADR-0006): app logic uses [Locon](https://locon.dev) (crate
//! `locon`: `locon::t!`, `locon::set_locale`); [`setup!`] embeds the app's `locales/` and exports the
//! string table the generated SwiftUI / Compose UI reads (one FFI call at start and after a language
//! change).
use locon::{Assets, Locon, global, install, is_rtl, parse_locale};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

pub use include_dir;
pub use locon;

/// Locale files embedded with `include_dir!` (app logic, see `setup!`).
pub fn load_embedded(dir: &include_dir::Dir) -> Assets {
    let mut out = Assets::new();
    for f in dir.files() {
        let p = f.path();
        if p.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let locale = p.file_stem().unwrap().to_string_lossy().to_string();
        // `realnative check` rejects malformed files before a build; skip them defensively.
        if let Some(text) = f.contents_utf8()
            && let Ok(map) = parse_locale(text)
        {
            out.insert(locale, map);
        }
    }
    out
}

/// The language the user chose (`None`: follow the device) and the device's preferred languages.
static CHOICE: Mutex<Option<String>> = Mutex::new(None);
static DEVICE: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Counts choices, so the runtime stores one even when the language itself stays the same.
static CHOICES: AtomicU64 = AtomicU64::new(0);

/// Changes when the language or the stored choice changes (the UI reloads its table then).
#[doc(hidden)]
pub fn __revision() -> u64 {
    global().map_or(0, |l| l.revision()) + CHOICES.load(Ordering::SeqCst)
}

/// Switches the app's language and remembers the choice across launches (the runtime stores it in
/// `UserDefaults` / `SharedPreferences` and restores it at the next start). `None` follows the
/// device's languages again. Use this for a language picker; `locon::set_locale` changes the language
/// for this run only.
///
/// ```ignore
/// realnative_l10n::set_language(Some("de"));
/// realnative_l10n::set_language(None); // system language
/// ```
pub fn set_language(language: Option<&str>) {
    *CHOICE.lock().unwrap() = language.map(str::to_string);
    CHOICES.fetch_add(1, Ordering::SeqCst);
    let Some(l) = global() else { return };
    match language {
        Some(lang) => l.set_locale(Some(lang)),
        None => l.use_device_locales(&DEVICE.lock().unwrap()),
    }
}

/// The language set with [`set_language`] (restored at start), or `None` when following the device.
pub fn language() -> Option<String> {
    CHOICE.lock().unwrap().clone()
}

/// The locale to format dates and numbers in (BCP 47): the app's current language, with the region
/// of the device's preferred language when that is the same language (`de` → `de-AT` on a device set
/// to German (Austria)). Without Locon (unit tests): the device's first language, else `en`.
pub fn format_locale() -> String {
    let device = DEVICE.lock().unwrap().clone();
    let Some(app) = global().map(|l| l.locale()) else {
        return device.first().cloned().unwrap_or_else(|| "en".into());
    };
    // The app's locale already names a region (`pt-BR`): keep it.
    if app.contains(['-', '_']) {
        return app;
    }
    let lang = |tag: &str| tag.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    device.into_iter().find(|d| lang(d) == lang(&app)).unwrap_or(app)
}

/// The table handed to the generated UI in one FFI call.
#[doc(hidden)]
pub struct Table {
    pub locale: String,
    pub rtl: bool,
    pub revision: u64,
    pub strings: HashMap<String, String>,
    /// The persisted choice ([`set_language`]); the runtime stores it.
    pub chosen: Option<String>,
}

/// `start`: the device's preferred languages and the choice the runtime stored last time.
#[doc(hidden)]
pub fn __table(
    dir: &'static include_dir::Dir<'static>,
    project: &str,
    start: Option<(Vec<String>, Option<String>)>,
) -> Table {
    let l = match global() {
        Some(l) => l,
        None => install(Locon::new(load_embedded(dir), project)),
    };
    if let Some((device, saved)) = start {
        *DEVICE.lock().unwrap() = device;
        // A choice app logic made before the UI started wins over the stored one.
        let choice = language().or(saved);
        set_language(choice.as_deref());
    }
    let locale = l.locale();
    Table {
        rtl: is_rtl(&locale),
        revision: __revision(),
        strings: l.table(&locale),
        locale,
        chosen: language(),
    }
}

/// Wires the app's localization (once, in app logic): embeds `locales/*.json` from the app root and
/// exports the functions the generated UI calls. `source` is `app.source_language`.
///
/// ```ignore
/// realnative_l10n::setup!(source = "en");
/// ```
#[macro_export]
macro_rules! setup {
    (source = $source:literal) => {
        static __RN_LOCON_DIR: $crate::include_dir::Dir<'static> =
            $crate::include_dir::include_dir!("$CARGO_MANIFEST_DIR/../locales");

        /// Strings of the current locale for the generated UI (one FFI call).
        #[derive(uniffi::Record)]
        pub struct RnLoconTable {
            pub locale: String,
            pub rtl: bool,
            pub revision: u64,
            pub strings: std::collections::HashMap<String, String>,
            pub chosen: Option<String>,
        }

        impl From<$crate::Table> for RnLoconTable {
            fn from(t: $crate::Table) -> Self {
                Self {
                    locale: t.locale,
                    rtl: t.rtl,
                    revision: t.revision,
                    strings: t.strings,
                    chosen: t.chosen,
                }
            }
        }

        /// At startup: the language the user chose last time (`saved`), else the first of the
        /// device's preferred languages the app has; returns its strings.
        #[uniffi::export]
        pub fn rn_locon_start(preferred: Vec<String>, saved: Option<String>) -> RnLoconTable {
            $crate::__table(&__RN_LOCON_DIR, $source, Some((preferred, saved))).into()
        }

        /// The current strings (after the revision changed).
        #[uniffi::export]
        pub fn rn_locon_table() -> RnLoconTable {
            $crate::__table(&__RN_LOCON_DIR, $source, None).into()
        }

        /// Changes when app logic switched the language.
        #[uniffi::export]
        pub fn rn_locon_revision() -> u64 {
            $crate::__revision()
        }
    };
}
