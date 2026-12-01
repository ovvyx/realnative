//! Assembles the framework files the CLI embeds (`framework_parts.rs`) into `$OUT_DIR/framework`:
//! from the repository when the CLI is built in a checkout, otherwise from `assets/` (the published
//! crate, filled by `realnative dev package-assets`).
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

include!("framework_parts.rs");

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let repo = manifest.join("../..");
    let src = if repo.join("runtime/RealNativeRuntime").is_dir() { repo } else { manifest.join("assets") };
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("framework");
    let _ = std::fs::remove_dir_all(&out);
    for part in FRAMEWORK_PARTS {
        let from = src.join(part);
        println!("cargo:rerun-if-changed={}", from.display());
        copy_part(&from, &out.join(part))
            .unwrap_or_else(|e| panic!("framework part {} (from {}): {e}", part, from.display()));
    }
    rename_manifests(&out, MANIFEST_STORED, "Cargo.toml").expect("restoring Cargo.toml files");
    // A fingerprint of the embedded files: an unpacked copy is reused only when it matches.
    let mut h = std::collections::hash_map::DefaultHasher::new();
    hash_tree(&out, &out, &mut h);
    println!("cargo:rustc-env=RN_FRAMEWORK_HASH={:016x}", h.finish());
}

fn hash_tree(base: &Path, dir: &Path, h: &mut impl Hasher) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            hash_tree(base, &p, h);
        } else {
            p.strip_prefix(base).unwrap().hash(h);
            std::fs::read(&p).unwrap().hash(h);
        }
    }
}
