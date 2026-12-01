//! `realnative new`: create an app from the built-in template (written once; user-owned afterwards).
use anyhow::{Context, Result, bail};
use include_dir::{Dir, DirEntry};
use std::path::{Component, Path, PathBuf};

pub struct NewOptions {
    pub dest: PathBuf,
    pub name: String,
    pub bundle_id: String,
    /// A framework checkout to use (`[framework] path`); `None`: this CLI's version
    /// (`[framework] version`, crates from crates.io).
    pub framework: Option<PathBuf>,
}

/// The framework for apps created without `--framework`: the checkout this CLI was built from, when
/// it is still there (framework development); otherwise this CLI's version.
pub fn default_framework() -> Option<PathBuf> {
    crate::framework::checkout()
}

pub fn new_app(o: &NewOptions) -> Result<()> {
    if !o
        .name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_uppercase())
        || !o.name.chars().all(|c| c.is_ascii_alphanumeric())
    {
        bail!(
            "app name `{}` must be PascalCase letters/digits, e.g. `Counter`",
            o.name
        );
    }
    if o.dest.exists() && std::fs::read_dir(&o.dest)?.next().is_some() {
        bail!("{} already exists and is not empty", o.dest.display());
    }
    std::fs::create_dir_all(&o.dest)?;
    let dest = o.dest.canonicalize()?;
    // `[framework]` and the framework crates: from a checkout (paths) or this CLI's version.
    let (framework_line, dep) = match &o.framework {
        Some(f) => {
            let framework = f
                .canonicalize()
                .with_context(|| format!("framework checkout {}", f.display()))?;
            if !framework.join("crates/realnative").is_dir() {
                bail!(
                    "{} is not a RealNative checkout (no crates/realnative)",
                    framework.display()
                );
            }
            let rel = relative(&dest, &framework);
            (
                format!("# A local checkout of the RealNative repository (framework development).\npath = \"{rel}\""),
                Box::new(move |krate: &str| format!("{{ path = \"../{rel}/crates/{krate}\" }}")) as Box<dyn Fn(&str) -> String>,
            )
        }
        None => {
            let v = crate::framework::VERSION;
            (
                format!("# The RealNative version: the `realnative` command of this version builds the app.\nversion = \"{v}\""),
                Box::new(move |_: &str| format!("\"={v}\"")) as Box<dyn Fn(&str) -> String>,
            )
        }
    };
    let kotlin_package = o.bundle_id.replace('-', "_").to_lowercase();
    let vars = [
        ("__APP_NAME__", o.name.clone()),
        ("__BUNDLE_ID__", o.bundle_id.clone()),
        ("__KOTLIN_PACKAGE_PATH__", kotlin_package.replace('.', "/")),
        ("__KOTLIN_PACKAGE__", kotlin_package),
        ("__FRAMEWORK__", framework_line),
        ("__DEP_REALNATIVE_L10N__", dep("realnative-l10n")),
        ("__DEP_REALNATIVE_LOGIC__", dep("realnative-logic")),
        ("__DEP_REALNATIVE__", dep("realnative")),
        ("__IOS_MIN__", crate::config::IOS_MIN.into()),
        (
            "__ANDROID_MIN_SDK__",
            crate::config::ANDROID_MIN_SDK.to_string(),
        ),
    ];
    let subst = |s: &str| {
        vars.iter()
            .fold(s.to_string(), |acc, (k, v)| acc.replace(k, v))
    };
    write_dir(crate::framework::template(), &dest, &subst)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let gradlew = dest.join("native/android/gradlew");
        std::fs::set_permissions(&gradlew, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

fn write_dir(dir: &Dir, dest: &Path, subst: &dyn Fn(&str) -> String) -> Result<()> {
    for entry in dir.entries() {
        match entry {
            DirEntry::Dir(d) => write_dir(d, dest, subst)?,
            DirEntry::File(f) => {
                // Embedded paths start at the framework root (`templates/app/..`).
                let rel = f.path().strip_prefix("templates/app").unwrap_or(f.path());
                let path = dest.join(subst(&rel.to_string_lossy()));
                std::fs::create_dir_all(path.parent().unwrap())?;
                match std::str::from_utf8(f.contents()) {
                    Ok(text) => std::fs::write(&path, subst(text))?,
                    Err(_) => std::fs::write(&path, f.contents())?, // binary (gradle-wrapper.jar)
                }
            }
        }
    }
    Ok(())
}

/// Relative path from `from` (a directory) to `to`, both absolute.
pub fn relative(from: &Path, to: &Path) -> String {
    let f: Vec<Component> = from.components().collect();
    let t: Vec<Component> = to.components().collect();
    let common = f.iter().zip(&t).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = vec!["..".into(); f.len() - common];
    parts.extend(
        t[common..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().to_string()),
    );
    if parts.is_empty() {
        ".".into()
    } else {
        parts.join("/")
    }
}
