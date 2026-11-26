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

/// The dependency line for `app-logic/Cargo.toml` and the module's README (adapters to pass).
pub fn add(app: &App, module: &str) -> Result<String> {
    let framework = app.framework_dir();
    if !list(&framework).iter().any(|m| m == module) {
        bail!(
            "unknown module `{module}` (available: {})",
            list(&framework).join(", ")
        );
    }
    let crate_name = module.replace('_', "-");
    let path = format!("{}/modules/{module}", app.framework_rel_from("app-logic"));
    let readme =
        std::fs::read_to_string(modules_dir(&framework).join(module).join("README.md")).unwrap_or_default();
    Ok(format!(
        "Add to app-logic/Cargo.toml [dependencies]:\n    {crate_name} = {{ path = \"{path}\" }}\nthen `realnative generate`.\n\n{readme}"
    ))
}
