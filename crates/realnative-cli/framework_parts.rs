// The framework files the CLI embeds and unpacks for apps (`realnative new`, `generate`, `build`):
// the app template, the iOS Swift package, the Android runtime and the platform modules. Shared by
// `build.rs` (embeds them) and `realnative dev package-assets` (copies them into the crate before
// `cargo publish`, where the repository is not around).

/// Paths relative to the repository root (files or directories).
pub const FRAMEWORK_PARTS: &[&str] = &[
    "templates/app",
    "RealNative/Package.swift",
    "runtime/RealNativeRuntime/Sources",
    "runtime/RealNativeRuntime/Tests",
    "runtime/conformance",
    "runtime/android",
    "modules",
];

/// Build output, caches and local settings: never embedded.
pub const FRAMEWORK_SKIP: &[&str] = &[
    "target", "build", ".build", ".gradle", ".swiftpm", "DerivedData", "xcuserdata", "node_modules",
    ".DS_Store", "local.properties", ".kotlin", ".idea",
];

/// Copies `from` (a file or a directory) to `to`, skipping [`FRAMEWORK_SKIP`]; symbolic links are
/// followed.
pub fn copy_part(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    let meta = std::fs::metadata(from)?;
    if meta.is_file() {
        if let Some(p) = to.parent() {
            std::fs::create_dir_all(p)?;
        }
        std::fs::copy(from, to)?;
        return Ok(());
    }
    std::fs::create_dir_all(to)?;
    let mut entries: Vec<_> = std::fs::read_dir(from)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name();
        if FRAMEWORK_SKIP.iter().any(|s| name == *s) {
            continue;
        }
        copy_part(&e.path(), &to.join(&name))?;
    }
    Ok(())
}

/// `Cargo.toml` files in the parts (the app template, the modules) are stored as `Cargo.toml.in` in
/// the published crate: Cargo leaves directories with a `Cargo.toml` out of a package.
pub const MANIFEST_STORED: &str = "Cargo.toml.in";

/// Renames every file named `from` under `dir` to `to`.
pub fn rename_manifests(dir: &std::path::Path, from: &str, to: &str) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            rename_manifests(&p, from, to)?;
        } else if p.file_name().is_some_and(|n| n == from) {
            std::fs::rename(&p, p.with_file_name(to))?;
        }
    }
    Ok(())
}
