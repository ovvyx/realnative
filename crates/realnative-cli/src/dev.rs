//! Framework maintenance commands (`realnative dev ..`), run in the framework checkout.
//!
//! `module-bindings`: the UniFFI bindings of the platform modules (`modules/<name>/bindings/`) are
//! generated once per framework version and shipped with it, so the modules' iOS / Android adapters
//! do not depend on an app's generated code. Apps link the same Rust crates into their logic
//! library; the bindings' checksums verify at startup that the versions match.
use anyhow::{Context, Result, bail};
use camino::Utf8PathBuf;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Module folder name → its Rust library name (UniFFI namespace).
pub fn module_libs(framework: &Path) -> Result<Vec<(String, String)>> {
    let mut out = vec![];
    for m in crate::add::list(framework) {
        let toml: toml::Value =
            toml::from_str(&std::fs::read_to_string(framework.join("modules").join(&m).join("Cargo.toml"))?)?;
        let lib = toml
            .get("lib")
            .and_then(|l| l.get("name"))
            .and_then(|n| n.as_str())
            .map(String::from)
            .unwrap_or_else(|| m.clone());
        out.push((m, lib));
    }
    Ok(out)
}

/// Writes `modules/*/bindings`, or with `check` compares a fresh generation with them.
pub fn module_bindings(framework: &Path, check: bool) -> Result<()> {
    if !check {
        return write_bindings(framework, &framework.join("modules"));
    }
    let tmp = framework.join("target/realnative/module-bindings-check");
    let _ = std::fs::remove_dir_all(&tmp);
    for m in crate::add::list(framework) {
        std::fs::create_dir_all(tmp.join(&m))?;
    }
    write_bindings(framework, &tmp)?;
    let mut stale = vec![];
    for m in crate::add::list(framework) {
        let (fresh, shipped) = (tmp.join(&m).join("bindings"), framework.join("modules").join(&m).join("bindings"));
        for f in crate::util::files(&fresh) {
            let rel = f.strip_prefix(&fresh)?;
            if std::fs::read(&f).ok() != std::fs::read(shipped.join(rel)).ok() {
                stale.push(format!("modules/{m}/bindings/{}", rel.display()));
            }
        }
    }
    if !stale.is_empty() {
        bail!("out of date (run `realnative dev module-bindings`):\n  {}", stale.join("\n  "));
    }
    println!("module bindings are up to date");
    Ok(())
}

fn write_bindings(framework: &Path, modules_out: &Path) -> Result<()> {
    use uniffi_bindgen::bindings::{GenerateOptions, TargetLanguage, generate};
    let status = Command::new("cargo")
        .current_dir(framework)
        .args(["build", "-q", "-p", "realnative-modules-host"])
        .status()?;
    if !status.success() {
        bail!("building realnative-modules-host failed");
    }
    let ext = if cfg!(target_os = "macos") { "dylib" } else { "so" };
    // Where cargo put it: `CARGO_TARGET_DIR` (relative to the framework) or `target/`.
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(|d| framework.join(d))
        .unwrap_or_else(|| framework.join("target"));
    let source = target.join(format!("debug/libapp_logic.{ext}"));
    let tmp = framework.join("target/realnative/module-bindings");
    let cwd = std::env::current_dir()?;
    std::env::set_current_dir(framework)?;
    let mut result = Ok(());
    for lang in [TargetLanguage::Swift, TargetLanguage::Kotlin] {
        let out = tmp.join(format!("{lang:?}").to_lowercase());
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out)?;
        result = generate(GenerateOptions {
            languages: vec![lang],
            source: Utf8PathBuf::from_path_buf(source.clone()).map_err(|p| anyhow::anyhow!("{}", p.display()))?,
            out_dir: Utf8PathBuf::from_path_buf(out).map_err(|p| anyhow::anyhow!("{}", p.display()))?,
            config_override: None,
            format: false,
            crate_filter: None,
            metadata_no_deps: false,
        });
        if result.is_err() {
            break;
        }
    }
    std::env::set_current_dir(cwd)?;
    result.context("generating module bindings")?;
    for (m, lib) in module_libs(framework)? {
        let dest = modules_out.join(&m).join("bindings");
        let _ = std::fs::remove_dir_all(&dest);
        // Swift: the bindings, and a C module (header + module map) the Swift target imports.
        let swift = dest.join("swift");
        let ffi = dest.join(format!("{lib}FFI/include"));
        std::fs::create_dir_all(&swift)?;
        std::fs::create_dir_all(&ffi)?;
        let s = tmp.join("swift");
        std::fs::copy(s.join(format!("{lib}.swift")), swift.join(format!("{lib}.swift")))
            .with_context(|| format!("no Swift bindings for `{lib}`"))?;
        std::fs::copy(s.join(format!("{lib}FFI.h")), ffi.join(format!("{lib}FFI.h")))?;
        std::fs::write(
            ffi.join("module.modulemap"),
            format!("module {lib}FFI {{\n    header \"{lib}FFI.h\"\n    export *\n}}\n"),
        )?;
        // SwiftPM needs a source file in a C target; the functions come from the app's library.
        std::fs::write(
            dest.join(format!("{lib}FFI/{lib}FFI.c")),
            "// The functions are implemented in Rust and linked from the app's logic library.\n",
        )?;
        // Kotlin: `uniffi/<lib>/<lib>.kt`.
        let k = PathBuf::from("uniffi").join(&lib).join(format!("{lib}.kt"));
        let kd = dest.join("kotlin").join(&k);
        std::fs::create_dir_all(kd.parent().unwrap())?;
        std::fs::copy(tmp.join("kotlin").join(&k), &kd)
            .with_context(|| format!("no Kotlin bindings for `{lib}`"))?;
        if modules_out.starts_with(framework.join("modules")) {
            println!("modules/{m}/bindings: {lib}");
        }
    }
    Ok(())
}
