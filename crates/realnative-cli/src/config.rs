//! `realnative.toml` and the paths of an app.
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
pub struct Config {
    pub app: AppSection,
    #[serde(default)]
    pub ios: IosSection,
    #[serde(default)]
    pub android: AndroidSection,
    pub framework: FrameworkSection,
    #[serde(default)]
    pub links: LinksSection,
}

/// Deep links (`.link(..)` in `#[rn::app]`): URL schemes (`tasks://projects/1`) and web hosts
/// (`https://tasks.example.com/projects/1`: iOS universal links, Android app links).
#[derive(Debug, Default, Deserialize)]
pub struct LinksSection {
    #[serde(default)]
    pub schemes: Vec<String>,
    #[serde(default)]
    pub hosts: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct AppSection {
    pub name: String,
    pub bundle_id: String,
    pub kotlin_package: String,
    pub start_screen: String,
    #[serde(default = "default_lang")]
    pub source_language: String,
    /// The screen orientations the app runs in (`portrait`, `landscape` or `all`, the default).
    #[serde(default)]
    pub orientation: Orientation,
}

/// `[app] orientation`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    /// Every orientation the device allows (the platforms' default).
    #[default]
    All,
    /// Upright only.
    Portrait,
    /// Either landscape side.
    Landscape,
}

#[derive(Debug, Deserialize)]
pub struct IosSection {
    #[serde(default = "default_ios_min")]
    pub min_version: String,
    /// The iOS bundle identifier when it differs from `app.bundle_id` (an app that already ships
    /// with different ids per store). Also the audience of Sign in with Apple tokens.
    #[serde(default)]
    pub bundle_id: Option<String>,
}
impl Default for IosSection {
    fn default() -> Self {
        Self {
            min_version: default_ios_min(),
            bundle_id: None,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct AndroidSection {
    #[serde(default = "default_min_sdk")]
    pub min_sdk: u32,
    /// The Android application id when it differs from `app.bundle_id`.
    #[serde(default)]
    pub application_id: Option<String>,
}
impl Default for AndroidSection {
    fn default() -> Self {
        Self {
            min_sdk: default_min_sdk(),
            application_id: None,
        }
    }
}

/// Where the framework comes from: `version` (the CLI's embedded framework and the crates.io crates
/// of that version) or `path` (a local checkout of the repository, relative to the app root).
#[derive(Debug, Deserialize)]
pub struct FrameworkSection {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}

fn default_lang() -> String {
    "en".into()
}
/// Platform minimums (ADR-0011): iOS = the current major and the two before it; Android = what
/// Google Play services still supports (AndroidX/Compose allow 23).
pub const IOS_MIN: &str = "18.0";
pub const ANDROID_MIN_SDK: u32 = 24;

fn default_ios_min() -> String {
    IOS_MIN.into()
}
fn default_min_sdk() -> u32 {
    ANDROID_MIN_SDK
}

/// An app on disk: its root and parsed configuration.
pub struct App {
    pub root: PathBuf,
    pub config: Config,
    /// The framework's root (absolute): the checkout, or the unpacked embedded framework.
    pub framework: PathBuf,
}

impl App {
    /// Finds `realnative.toml` in `start` or its parents.
    pub fn discover(start: &Path) -> Result<App> {
        let mut dir = start
            .canonicalize()
            .with_context(|| format!("{}", start.display()))?;
        loop {
            let candidate = dir.join("realnative.toml");
            if candidate.is_file() {
                let text = std::fs::read_to_string(&candidate)?;
                let config: Config = toml::from_str(&text)
                    .with_context(|| format!("parsing {}", candidate.display()))?;
                validate(&config)?;
                let framework = match (&config.framework.path, &config.framework.version) {
                    (Some(p), None) => {
                        let f = dir.join(p);
                        f.canonicalize().unwrap_or(f)
                    }
                    (None, Some(v)) if v == crate::framework::VERSION => {
                        crate::framework::link_into_app(&dir, &crate::framework::unpacked()?)?
                    }
                    (None, Some(v)) => bail!(
                        "this app uses RealNative {v}, the `realnative` command is {}: `cargo install realnative-cli --version {v}` (or change `[framework] version` and the realnative crate versions in app-logic and app-ui)",
                        crate::framework::VERSION
                    ),
                    _ => bail!("realnative.toml: `[framework]` needs either `version = \"..\"` or `path = \"..\"` (a checkout)"),
                };
                return Ok(App { root: dir, config, framework });
            }
            if !dir.pop() {
                bail!(
                    "no realnative.toml found in {} or its parents (create an app with `realnative new`)",
                    start.display()
                );
            }
        }
    }

    pub fn ui_src(&self) -> PathBuf {
        self.root.join("app-ui/src")
    }
    pub fn logic_src(&self) -> PathBuf {
        self.root.join("app-logic/src")
    }
    pub fn generated(&self) -> PathBuf {
        self.root.join("generated")
    }
    /// The framework's root (absolute).
    pub fn framework_dir(&self) -> PathBuf {
        self.framework.clone()
    }
    /// The framework's root as written into generated files read from `from` (a directory inside
    /// the app), always relative: a checkout's `[framework] path` (the app and the checkout move
    /// together), or `.realnative/framework`, the app's link to the unpacked framework. Generated
    /// files are committed; they hold no path of one machine.
    pub fn framework_rel_from(&self, from_inside_app: &str) -> String {
        let depth = from_inside_app.split('/').filter(|s| !s.is_empty()).count();
        let root = match &self.config.framework.path {
            Some(p) => p.trim_end_matches('/').to_string(),
            None => crate::framework::APP_LINK.to_string(),
        };
        format!("{}{root}", "../".repeat(depth))
    }
    /// Rust library name of `app-logic` (UniFFI namespace), from its Cargo.toml.
    pub fn logic_lib_name(&self) -> Result<String> {
        let text = std::fs::read_to_string(self.root.join("app-logic/Cargo.toml"))?;
        let v: toml::Value = toml::from_str(&text)?;
        let name = v
            .get("lib")
            .and_then(|l| l.get("name"))
            .or_else(|| v.get("package").and_then(|p| p.get("name")))
            .and_then(|n| n.as_str())
            .context("app-logic/Cargo.toml has no package name")?;
        Ok(name.replace('-', "_"))
    }
}

impl Config {
    /// `ios.bundle_id`, else `app.bundle_id`.
    pub fn ios_bundle_id(&self) -> &str {
        self.ios.bundle_id.as_deref().unwrap_or(&self.app.bundle_id)
    }

    /// `android.application_id`, else `app.bundle_id`.
    pub fn android_application_id(&self) -> &str {
        self.android.application_id.as_deref().unwrap_or(&self.app.bundle_id)
    }
}

fn validate(c: &Config) -> Result<()> {
    let ident = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
    };
    if !ident(&c.app.kotlin_package) || c.app.kotlin_package.starts_with('.') {
        bail!(
            "app.kotlin_package `{}` is not a valid Kotlin package",
            c.app.kotlin_package
        );
    }
    for (field, id) in [
        ("app.bundle_id", Some(&c.app.bundle_id)),
        ("ios.bundle_id", c.ios.bundle_id.as_ref()),
        ("android.application_id", c.android.application_id.as_ref()),
    ] {
        if let Some(id) = id
            && !ident(&id.replace('-', "_"))
        {
            bail!("{field} `{id}` is not a valid bundle identifier");
        }
    }
    Ok(())
}
