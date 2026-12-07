//! Native modules: `native_modules/<name>/` = Rust contract crate + Swift package + Gradle module
//! + `module.toml` (ADR-0004). The generator only reads them.
use crate::check::Diagnostic;
use crate::config::App;
use crate::util::rs_files;
use anyhow::{Context, Result};
use realnative_ir::{Contract, scan_module};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// `module.toml`. Unknown keys are rejected: e.g. raw Info.plist keys would be silently
/// ignored by Xcode as build settings (spike 4), so they are handled by `doctor`, not here.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModuleToml {
    name: String,
    /// iOS library product (the framework's `RealNative` package, or the module's `Package.swift`).
    #[serde(default)]
    ios_product: Option<String>,
    /// A framework module with its own `Package.swift` (it brings a dependency, e.g. a vendor SDK,
    /// that apps not using the module should not resolve): added to an app's package only when used.
    #[serde(default)]
    ios_package: bool,
    /// iOS `UIBackgroundModes` the module needs (`remote-notification` for data pushes).
    #[serde(default)]
    ios_background_modes: Vec<String>,
    /// iOS entitlement keys the module needs in the app's `.entitlements` (`aps-environment` for
    /// pushes): without them the system refuses the capability at run time, silently for the user.
    #[serde(default)]
    ios_entitlements: Vec<String>,
    /// String keys the module reads from the app's Info.plist, with their values: usually a build
    /// setting the app defines out of git (`"$(GOOGLE_MAPS_IOS_API_KEY)"` from Config/Local.xcconfig).
    #[serde(default)]
    ios_info_plist: BTreeMap<String, String>,
    #[serde(default)]
    permissions: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct Module {
    pub name: String,
    /// A platform module of the framework (`<framework>/modules/<name>`, versioned with it; its
    /// bindings ship with it), else an app module (`native_modules/<name>`).
    pub framework: bool,
    /// Rust library name (UniFFI namespace) if the module has a Rust crate.
    pub lib_name: Option<String>,
    /// Product name from the module's `Package.swift`, if it has an iOS side.
    pub ios_product: Option<String>,
    /// A framework module with its own Swift package (`module.toml` `ios_package`).
    pub own_package: bool,
    pub has_android: bool,
    pub contracts: Vec<Contract>,
    /// UI-scoped contract → Kotlin package of its `@Composable fun remember<Contract>()`.
    pub ui_factory_packages: BTreeMap<String, String>,
    pub permissions: BTreeMap<String, String>,
    /// iOS `UIBackgroundModes` (`module.toml` `ios_background_modes`).
    pub ios_background_modes: Vec<String>,
    /// iOS entitlement keys (`module.toml` `ios_entitlements`).
    pub ios_entitlements: Vec<String>,
    /// Info.plist string keys (`module.toml` `ios_info_plist`).
    pub ios_info_plist: BTreeMap<String, String>,
    /// The platforms the app uses the module on: both for `[dependencies]`, one for a
    /// `[target.'cfg(target_os = "ios" | "android")'.dependencies]` entry.
    pub ios: bool,
    pub android: bool,
}

/// (iOS, Android): where `app-logic/Cargo.toml` depends on framework module `m` (a path ending in
/// `modules/<m>` or the package `realnative-<m>`). Not found (the app's own modules): both.
fn platforms(app_logic_toml: &str, m: &str) -> (bool, bool) {
    let Ok(doc) = app_logic_toml.parse::<toml::Table>() else { return (true, true) };
    let package = format!("realnative-{}", m.replace('_', "-"));
    let names = |deps: Option<&toml::Value>| -> bool {
        deps.and_then(|d| d.as_table()).is_some_and(|t| {
            t.iter().any(|(k, v)| {
                k == &package
                    || v.get("package").and_then(|p| p.as_str()) == Some(package.as_str())
                    || v.get("path").and_then(|p| p.as_str()).is_some_and(|p| p.trim_end_matches('/').ends_with(&format!("modules/{m}")))
            })
        })
    };
    if names(doc.get("dependencies")) {
        return (true, true);
    }
    let (mut ios, mut android) = (false, false);
    if let Some(targets) = doc.get("target").and_then(|t| t.as_table()) {
        for (cfg, t) in targets {
            if names(t.get("dependencies")) {
                ios |= cfg.contains("target_os = \"ios\"");
                android |= cfg.contains("target_os = \"android\"");
            }
        }
    }
    if ios || android { (ios, android) } else { (true, true) }
}

/// All files with `ext` under `dir`, sorted.
fn files_with_ext(dir: &std::path::Path, ext: &str) -> Vec<PathBuf> {
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(files_with_ext(&p, ext));
            } else if p.extension().is_some_and(|x| x == ext) {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// permission → (Info.plist usage key, Android permissions)
pub const PERMISSIONS: &[(&str, Option<&str>, &[&str])] = &[
    (
        "camera",
        Some("NSCameraUsageDescription"),
        &["android.permission.CAMERA"],
    ),
    (
        "microphone",
        Some("NSMicrophoneUsageDescription"),
        &["android.permission.RECORD_AUDIO"],
    ),
    (
        "speech_recognition",
        Some("NSSpeechRecognitionUsageDescription"),
        &[],
    ),
    ("photo_library", Some("NSPhotoLibraryUsageDescription"), &[]),
    // Android: USE_BIOMETRIC comes with androidx.biometric (a normal permission, no prompt).
    ("face_id", Some("NSFaceIDUsageDescription"), &[]),
    // iOS asks without an Info.plist key (`request_permission`).
    (
        "notifications",
        None,
        &["android.permission.POST_NOTIFICATIONS"],
    ),
    (
        "location_when_in_use",
        Some("NSLocationWhenInUseUsageDescription"),
        // Android 12+ asks for both together (the user may allow only the approximate one).
        &["android.permission.ACCESS_FINE_LOCATION", "android.permission.ACCESS_COARSE_LOCATION"],
    ),
];

fn d(file: String, message: String) -> Diagnostic {
    Diagnostic {
        file,
        line: 1,
        column: 1,
        message,
    }
}

pub fn discover(app: &App, diags: &mut Vec<Diagnostic>) -> Result<Vec<Module>> {
    let app_logic_toml =
        std::fs::read_to_string(app.root.join("app-logic/Cargo.toml")).unwrap_or_default();
    // Framework modules the app's logic depends on (`<framework>/modules/<name>` path dependencies),
    // then the app's own modules.
    let framework = app.framework_dir();
    let mut dirs: Vec<(PathBuf, bool)> = crate::add::list(&framework)
        .into_iter()
        .filter(|m| {
            // A path into the checkout's modules, or the module's package (from crates.io).
            (app_logic_toml.contains(&format!("modules/{m}\""))
                || app_logic_toml.contains(&format!("\"realnative-{}\"", m.replace('_', "-"))))
                && !app_logic_toml.contains(&format!("native_modules/{m}\""))
        })
        .map(|m| (crate::add::modules_dir(&framework).join(m), true))
        .collect();
    let root = app.root.join("native_modules");
    if root.is_dir() {
        let mut own: Vec<PathBuf> = std::fs::read_dir(&root)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.join("module.toml").is_file())
            .collect();
        own.sort();
        dirs.extend(own.into_iter().map(|d| (d, false)));
    }
    let mut out = vec![];
    for (dir, is_framework) in dirs {
        let folder = dir.file_name().unwrap().to_string_lossy().to_string();
        let rel = |f: &str| {
            if is_framework {
                format!("<framework>/modules/{folder}/{f}")
            } else {
                format!("native_modules/{folder}/{f}")
            }
        };
        let text = std::fs::read_to_string(dir.join("module.toml"))?;
        let mt: ModuleToml = match toml::from_str(&text) {
            Ok(m) => m,
            Err(e) => {
                diags.push(d(rel("module.toml"), e.message().to_string()));
                continue;
            }
        };
        if mt.name != folder {
            diags.push(d(
                rel("module.toml"),
                format!("name `{}` must match the folder name `{folder}`", mt.name),
            ));
        }
        for p in mt.permissions.keys() {
            if !PERMISSIONS.iter().any(|(k, _, _)| k == p) {
                let known: Vec<_> = PERMISSIONS.iter().map(|(k, _, _)| *k).collect();
                diags.push(d(
                    rel("module.toml"),
                    format!("unknown permission `{p}` (known: {})", known.join(", ")),
                ));
            }
        }

        let (mut lib_name, mut contracts) = (None, vec![]);
        if dir.join("Cargo.toml").is_file() {
            let v: toml::Value = toml::from_str(&std::fs::read_to_string(dir.join("Cargo.toml"))?)
                .context("module Cargo.toml")?;
            let pkg = v
                .get("package")
                .and_then(|p| p.get("name"))
                .and_then(|n| n.as_str())
                .unwrap_or(&folder)
                .to_string();
            let lib = v
                .get("lib")
                .and_then(|l| l.get("name"))
                .and_then(|n| n.as_str())
                .map(String::from)
                .unwrap_or_else(|| pkg.replace('-', "_"));
            if !is_framework && !app_logic_toml.contains(&format!("native_modules/{folder}\"")) {
                diags.push(d("app-logic/Cargo.toml".into(), format!(
                    "native module `{folder}` has a Rust crate; add it to app-logic: `{pkg} = {{ path = \"../native_modules/{folder}\" }}`")));
            }
            for f in rs_files(&dir.join("src"))? {
                let src = std::fs::read_to_string(&f)?;
                let file = syn::parse_file(&src).with_context(|| f.display().to_string())?;
                let mut problems = vec![];
                scan_module(&file, &mut contracts, &mut problems);
                for e in problems {
                    let s = e.span().start();
                    diags.push(Diagnostic {
                        file: f
                            .strip_prefix(&app.root)
                            .unwrap_or(&f)
                            .display()
                            .to_string(),
                        line: s.line,
                        column: s.column + 1,
                        message: e.to_string(),
                    });
                }
            }
            lib_name = Some(lib);
        }
        let ios_product = mt.ios_product.clone().or_else(|| std::fs::read_to_string(dir.join("Package.swift"))
            .ok()
            .and_then(|s| {
                let i = s.find(".library(name:")?;
                let rest = &s[i..];
                let a = rest.find('"')? + 1;
                let b = rest[a..].find('"')? + a;
                Some(rest[a..b].to_string())
            }));
        // UI-scoped contracts: the root view creates the adapter through a factory the module provides.
        let has_android = dir.join("build.gradle.kts").is_file();
        let mut ui_factory_packages = BTreeMap::new();
        for c in contracts.iter().filter(|c| c.ui_scoped) {
            if ios_product.is_some() {
                let needle = format!("func make{}(", c.name);
                let found = files_with_ext(&dir.join("ios"), "swift")
                    .iter()
                    .any(|f| std::fs::read_to_string(f).is_ok_and(|s| s.contains(&needle)));
                if !found {
                    diags.push(d(rel("ios"), format!(
                        "UI-scoped contract `{0}` needs a factory in the Swift package: `@MainActor public func make{0}() -> any {0}`",
                        c.name
                    )));
                }
            }
            if has_android {
                let needle = format!("fun remember{}(", c.name);
                let found = files_with_ext(&dir.join("android"), "kt")
                    .iter()
                    .filter_map(|f| std::fs::read_to_string(f).ok())
                    .find(|s| s.contains(&needle));
                match found.as_deref().and_then(|s| {
                    s.lines()
                        .find_map(|l| l.trim().strip_prefix("package "))
                        .map(|p| p.trim().to_string())
                }) {
                    Some(pkg) => {
                        ui_factory_packages.insert(c.name.clone(), pkg);
                    }
                    None => diags.push(d(rel("android"), format!(
                        "UI-scoped contract `{0}` needs a factory in the Gradle module: `@Composable fun remember{0}(): {0}` in a file with a `package` declaration",
                        c.name
                    ))),
                }
            }
        }
        let (ios, android) =
            if is_framework { platforms(&app_logic_toml, &folder) } else { (true, true) };
        out.push(Module {
            ios,
            android,
            framework: is_framework,
            name: folder,
            has_android,
            ui_factory_packages,
            lib_name,
            ios_product,
            own_package: mt.ios_package,
            contracts,
            permissions: mt.permissions,
            ios_background_modes: mt.ios_background_modes,
            ios_entitlements: mt.ios_entitlements,
            ios_info_plist: mt.ios_info_plist,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn platform_dependencies_limit_a_module_to_that_platform() {
        let toml = r#"
[dependencies]
review = { package = "realnative-review", path = "../modules/review" }

[target.'cfg(target_os = "android")'.dependencies]
google-sign-in = { package = "realnative-google-sign-in", version = "0.1" }

[target.'cfg(target_os = "ios")'.dependencies]
apple-sign-in = { path = "../../realnative/modules/apple_sign_in" }
"#;
        assert_eq!(super::platforms(toml, "review"), (true, true));
        assert_eq!(super::platforms(toml, "google_sign_in"), (false, true));
        assert_eq!(super::platforms(toml, "apple_sign_in"), (true, false));
        assert_eq!(super::platforms(toml, "storage"), (true, true));
    }

    /// A framework module whose Android code uses `Manifest.permission.X` declares a permission in
    /// its `module.toml` that puts `android.permission.X` in the app's manifest (without it Android
    /// refuses the request at once: notifications lost theirs once).
    #[test]
    fn framework_modules_declare_the_android_permissions_they_use() {
        let modules = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modules");
        for m in std::fs::read_dir(&modules).unwrap().flatten() {
            let dir = m.path();
            let Ok(toml) = std::fs::read_to_string(dir.join("module.toml")) else { continue };
            let t: toml::Table = toml.parse().unwrap();
            let declared: Vec<&str> = t
                .get("permissions")
                .and_then(|p| p.as_table())
                .map(|p| p.keys().map(String::as_str).collect())
                .unwrap_or_default();
            let granted: Vec<&str> = super::PERMISSIONS
                .iter()
                .filter(|(k, _, _)| declared.contains(k))
                .flat_map(|(_, _, a)| a.iter().copied())
                .collect();
            let Ok(files) = std::fs::read_dir(dir.join("android")) else { continue };
            for f in files.flatten() {
                let src = std::fs::read_to_string(f.path()).unwrap_or_default();
                for part in src.split("Manifest.permission.").skip(1) {
                    let name: String = part.chars().take_while(|c| c.is_ascii_uppercase() || *c == '_').collect();
                    let full = format!("android.permission.{name}");
                    assert!(granted.contains(&full.as_str()), "{}: uses {full} but module.toml declares no permission for it", dir.display());
                }
            }
        }
    }
}
