//! `realnative add <module>`: how to use a platform module of the framework (`modules/<name>`).
//! Modules are versioned with the framework and never copied into the app: the app-logic crate
//! depends on the module's Rust contract, the generated packages link its iOS / Android adapters.
//! Nothing is written: `app-logic/Cargo.toml` and the host apps are the user's files.
use crate::config::App;
use anyhow::{Result, bail};
use std::path::PathBuf;

/// The framework checkout's `modules/` directory.
pub fn modules_dir(framework: &std::path::Path) -> PathBuf {
    framework.join("modules")
}

/// Names of the framework's platform modules.
pub fn list(framework: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(modules_dir(framework))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("module.toml").is_file())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    v.sort();
    v
}

/// `app-logic/Cargo.toml` line of a framework module: the package `realnative-<module>` (its Rust
/// library keeps the module's name: `use http::..`), from the checkout or crates.io.
pub fn dependency_line(app: &App, module: &str) -> String {
    let key = module.replace('_', "-");
    match &app.config.framework.path {
        Some(_) => format!(
            "{key} = {{ package = \"realnative-{key}\", path = \"{}/modules/{module}\" }}",
            app.framework_rel_from("app-logic")
        ),
        None => format!("{key} = {{ package = \"realnative-{key}\", version = \"={}\" }}", crate::framework::VERSION),
    }
}

/// The dependency line for `app-logic/Cargo.toml` and the module's README (adapters to pass).
pub fn add(app: &App, module: &str) -> Result<String> {
    let framework = app.framework_dir();
    if !list(&framework).iter().any(|m| m == module) {
        bail!(
            "unknown module `{module}` (available: {})",
            list(&framework).join(", ")
        );
    }
    let readme =
        std::fs::read_to_string(modules_dir(&framework).join(module).join("README.md")).unwrap_or_default();
    Ok(format!(
        "Add to app-logic/Cargo.toml [dependencies]:\n    {}\nthen `realnative generate`.\n\n{readme}",
        dependency_line(app, module)
    ))
}
