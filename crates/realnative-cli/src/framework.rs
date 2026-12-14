//! The framework an app builds with: a local checkout (`[framework] path`, for framework
//! development) or the files embedded in this CLI (`[framework] version`), unpacked once per version
//! into `~/.realnative/framework/<version>` (`REALNATIVE_HOME` moves `~/.realnative`).
use anyhow::{Context, Result, bail};
use include_dir::{Dir, include_dir};
use std::path::{Path, PathBuf};

static FRAMEWORK: Dir = include_dir!("$OUT_DIR/framework");

/// This CLI's version: the framework version it embeds and the crates it generates for.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const HASH: &str = env!("RN_FRAMEWORK_HASH");

/// The app template (`realnative new`).
pub fn template() -> &'static Dir<'static> {
    FRAMEWORK.get_dir("templates/app").expect("the app template is embedded")
}

/// The repository this CLI was built from, when it is still there (a framework checkout).
pub fn checkout() -> Option<PathBuf> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if p.join("crates/realnative").is_dir() { p.canonicalize().ok() } else { None }
}

/// The checkout this CLI was built from, or the embedded framework unpacked.
pub fn default_root() -> Result<PathBuf> {
    match checkout() {
        Some(p) => Ok(p),
        None => unpacked(),
    }
}

fn home() -> Result<PathBuf> {
    if let Some(h) = std::env::var_os("REALNATIVE_HOME").filter(|h| !h.is_empty()) {
        return Ok(PathBuf::from(h));
    }
    let home = std::env::var_os("HOME").context("HOME is not set (or set REALNATIVE_HOME)")?;
    Ok(PathBuf::from(home).join(".realnative"))
}

/// The embedded framework, unpacked (once: an existing copy with the same contents is reused).
pub fn unpacked() -> Result<PathBuf> {
    let base = home()?.join("framework");
    let dir = base.join(VERSION);
    let stamp = dir.join(".realnative-framework");
    if std::fs::read_to_string(&stamp).is_ok_and(|s| s.trim() == HASH) {
        return Ok(dir);
    }
    std::fs::create_dir_all(&base).with_context(|| format!("creating {}", base.display()))?;
    let tmp = base.join(format!(".{VERSION}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    write_dir(&FRAMEWORK, &tmp)?;
    // The Swift package's own folder links to the runtime and the modules, as in the repository
    // (Xcode reads a local package's whole folder).
    #[cfg(unix)]
    for (link, target) in [
        ("RealNative/runtime", "../runtime/RealNativeRuntime"),
        ("RealNative/modules", "../modules"),
        ("RealNative/conformance", "../runtime/conformance"),
    ] {
        std::os::unix::fs::symlink(target, tmp.join(link)).with_context(|| format!("linking {link}"))?;
    }
    #[cfg(not(unix))]
    bail!("building iOS and Android apps needs macOS or Linux");
    std::fs::write(tmp.join(".realnative-framework"), HASH)?;
    if dir.exists() {
        std::fs::remove_dir_all(&dir).with_context(|| format!("replacing {}", dir.display()))?;
    }
    std::fs::rename(&tmp, &dir).with_context(|| format!("moving the framework to {}", dir.display()))?;
    Ok(dir)
}

/// The app's link to the framework it builds with (`[framework] version`), relative to the app
/// root; git-ignored. Generated files reach the framework through it.
pub const APP_LINK: &str = ".realnative/framework";

/// Points `<app>/.realnative/framework` at `framework` (made again when it points elsewhere: another
/// version, another machine's copy); returns the link.
pub fn link_into_app(app_root: &Path, framework: &Path) -> Result<PathBuf> {
    let link = app_root.join(APP_LINK);
    if std::fs::read_link(&link).is_ok_and(|t| t == framework) {
        return Ok(link);
    }
    if let Some(dir) = link.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    if link.symlink_metadata().is_ok() {
        std::fs::remove_file(&link).with_context(|| format!("replacing {}", link.display()))?;
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(framework, &link).with_context(|| format!("linking {}", link.display()))?;
    #[cfg(not(unix))]
    bail!("building iOS and Android apps needs macOS or Linux");
    Ok(link)
}

fn write_dir(d: &Dir, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for f in d.files() {
        let p = to.join(f.path().file_name().unwrap());
        std::fs::write(&p, f.contents()).with_context(|| format!("writing {}", p.display()))?;
        // Gradle wrappers and scripts stay runnable.
        #[cfg(unix)]
        if p.extension().is_none() || p.extension().is_some_and(|e| e == "sh") {
            use std::os::unix::fs::PermissionsExt;
            if f.contents().starts_with(b"#!") {
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755))?;
            }
        }
    }
    for sub in d.dirs() {
        write_dir(sub, &to.join(sub.path().file_name().unwrap()))?;
    }
    Ok(())
}

/// Copies the embedded parts from the repository into `crates/realnative-cli/assets` (before
/// `cargo publish`: the published crate has no repository around it).
pub fn package_assets(repo: &Path) -> Result<PathBuf> {
    let assets = repo.join("crates/realnative-cli/assets");
    if !repo.join("runtime/RealNativeRuntime").is_dir() {
        bail!("{} is not a RealNative checkout", repo.display());
    }
    let _ = std::fs::remove_dir_all(&assets);
    for part in FRAMEWORK_PARTS {
        copy_part(&repo.join(part), &assets.join(part)).with_context(|| format!("copying {part}"))?;
    }
    rename_manifests(&assets, "Cargo.toml", MANIFEST_STORED)?;
    Ok(assets)
}

include!("../framework_parts.rs");
