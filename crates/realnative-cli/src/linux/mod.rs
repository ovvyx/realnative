//! The Wayland desktop targets share the UI generator and link to one native widget toolkit.
mod rust;

use crate::config::App;
use crate::{generate, util};
use anyhow::{Context, Result, bail, ensure};
use clap::ValueEnum;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Copy, ValueEnum)]
pub enum Backend {
    #[value(name = "linux-gtk")]
    Gtk,
    #[value(name = "linux-qt")]
    Qt,
}

impl Backend {
    pub fn target(self) -> &'static str {
        match self {
            Self::Gtk => "linux-gtk",
            Self::Qt => "linux-qt",
        }
    }

    fn generated(self, app: &App) -> PathBuf {
        app.generated().join(self.target())
    }

    fn stage(self, app: &App) -> PathBuf {
        app.root.join("target/realnative").join(self.target())
    }
}

pub fn generate(
    app: &App,
    backend: Backend,
    screen: Option<&str>,
    force: bool,
) -> Result<generate::Outcome> {
    #[cfg(target_os = "linux")]
    let _lock = lock(app, backend)?;
    write_sources(app, backend, screen, force)
}

fn write_sources(
    app: &App,
    backend: Backend,
    screen: Option<&str>,
    force: bool,
) -> Result<generate::Outcome> {
    let analysis = generate::checked_analysis(app)?;
    let source = rust::render(app, &analysis, screen)
        .with_context(|| format!("generating {}", backend.target()))?;
    let toolkit = match backend {
        Backend::Gtk => include_str!("runtime/gtk.cpp"),
        Backend::Qt => include_str!("runtime/qt.cpp"),
    };
    let files = [
        ("app.rs", source.as_str()),
        ("widgets.rs", include_str!("runtime/widgets.rs")),
        ("build.rs", include_str!("runtime/build.rs")),
        ("widgets.h", include_str!("runtime/widgets.h")),
        ("widgets.cpp", toolkit),
        ("CMakeLists.txt", include_str!("runtime/CMakeLists.txt")),
    ]
    .into_iter()
    .map(|(name, source)| (name.to_string(), source.as_bytes().to_vec()))
    .collect();
    generate::write_generated(app, &backend.generated(app), files, force)
}

pub fn build(app: &App, backend: Backend, screen: Option<&str>, release: bool) -> Result<PathBuf> {
    #[cfg(target_os = "linux")]
    let _lock = lock(app, backend)?;
    build_app(app, backend, screen, release)
}

fn build_app(app: &App, backend: Backend, screen: Option<&str>, release: bool) -> Result<PathBuf> {
    ensure!(
        cfg!(target_os = "linux"),
        "desktop builds require a Linux host"
    );
    write_sources(app, backend, screen, false)?;
    let profile = if release { "release" } else { "debug" };
    let native_profile = if release { "Release" } else { "Debug" };
    let stage = backend.stage(app).join(profile);
    let output = stage.join("bin");

    let mut cmake = Command::new("cmake");
    let generated = backend.generated(app);
    let native_build = stage.join("cmake");
    let native_libs = native_build.join("lib");
    command(
        cmake
            .arg("-S")
            .arg(&generated)
            .arg("-B")
            .arg(&native_build)
            .arg(format!("-DRN_TARGET={}", backend.target()))
            .arg(format!("-DRN_OUTPUT={}", native_libs.display()))
            .arg(format!("-DCMAKE_BUILD_TYPE={native_profile}")),
    )
    .with_context(|| format!("configuring the {} widget library", backend.target()))?;
    command(
        Command::new("cmake")
            .arg("--build")
            .arg(&native_build)
            .args(["--config", native_profile])
            .arg("--parallel"),
    )?;

    // The generated app is its own workspace. The user's Cargo manifests and lockfile
    // stay in place, and the staged lock starts from the app's dependency versions.
    let logic = std::fs::read_to_string(app.root.join("app-logic/Cargo.toml"))?;
    let logic: toml::Value = toml::from_str(&logic)?;
    let package = logic
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(|p| p.as_str())
        .context("app-logic/Cargo.toml has no package name")?;
    let manifest = format!(
        r#"[package]
name = "realnative-desktop-app"
edition = "2024"
version = "0.0.0"
publish = false
build = "../../../../../generated/{target}/build.rs"

[[bin]]
name = "realnative-app"
path = "../../../../../generated/{target}/app.rs"

[workspace]

[dependencies]
rn-app-logic = {{ package = {package}, path = "../../../../../app-logic" }}
"#,
        target = backend.target(),
        package = toml::Value::String(package.into())
    );
    let cargo_project = stage.join("host");
    let cargo_manifest = cargo_project.join("Cargo.toml");
    util::write_if_changed(&cargo_manifest, manifest.as_bytes())?;
    seed_lockfile(&app.root.join("Cargo.lock"), &cargo_project)?;

    let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    let cargo_output = stage.join("cargo");
    cargo
        .current_dir(&app.root)
        .env("RN_WIDGET_LIBRARY", &native_libs)
        .args(["build", "--manifest-path"])
        .arg(&cargo_manifest)
        .args(["--target", "host-tuple", "--target-dir"])
        .arg(&cargo_output)
        .arg("--message-format=json-render-diagnostics")
        .stderr(Stdio::inherit());
    if release {
        cargo.arg("--release");
    }
    let built = cargo
        .output()
        .context("starting Cargo for the desktop app")?;
    ensure!(
        built.status.success(),
        "building the desktop app failed ({})",
        built.status
    );
    let artifact = built
        .stdout
        .split(|b| *b == b'\n')
        .filter_map(|line| serde_json::from_slice::<serde_json::Value>(line).ok())
        .filter(|message| {
            message["reason"] == "compiler-artifact"
                && message["target"]["name"] == "realnative-app"
        })
        .find_map(|message| message["executable"].as_str().map(PathBuf::from))
        .context("Cargo did not report the desktop executable")?;
    std::fs::create_dir_all(&output)?;
    for (source, name) in [
        (
            native_libs.join("librealnative_widgets.so"),
            "librealnative_widgets.so",
        ),
        (artifact, "realnative-app"),
    ] {
        // Replace the file by renaming so an app already running keeps its open inode.
        let pending = output.join(format!(".{name}.tmp"));
        let dest = output.join(name);
        std::fs::copy(source, &pending)?;
        std::fs::rename(&pending, &dest)
            .with_context(|| format!("installing {}", dest.display()))?;
    }
    Ok(output.join("realnative-app"))
}

pub fn run(app: &App, backend: Backend, screen: Option<&str>, release: bool) -> Result<()> {
    #[cfg(target_os = "linux")]
    let lock = lock(app, backend)?;
    let executable = build_app(app, backend, screen, release)?;
    let mut run = Command::new(executable);
    run.current_dir(&app.root);
    if matches!(backend, Backend::Gtk) {
        run.env("GDK_BACKEND", "wayland");
    }
    let mut child = run.spawn().with_context(|| format!("starting {run:?}"))?;
    #[cfg(target_os = "linux")]
    drop(lock);
    let status = child.wait()?;
    ensure!(status.success(), "desktop app exited with {status}");
    Ok(())
}

#[cfg(target_os = "linux")]
fn lock(app: &App, backend: Backend) -> Result<std::fs::File> {
    let stage = backend.stage(app);
    std::fs::create_dir_all(&stage)?;
    let path = stage.join("build.lock");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)?;
    rustix::fs::flock(&file, rustix::fs::FlockOperation::LockExclusive)
        .with_context(|| format!("locking {}", path.display()))?;
    Ok(file)
}

fn seed_lockfile(source: &Path, cargo_project: &Path) -> Result<()> {
    let lock = match std::fs::read(source) {
        Ok(lock) => lock,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("reading {}", source.display())),
    };
    let seed = cargo_project.join("app.lock");
    let cargo_lock = cargo_project.join("Cargo.lock");
    if std::fs::read(&seed).ok().as_deref() != Some(lock.as_slice()) || !cargo_lock.is_file() {
        std::fs::write(cargo_lock, &lock)?;
        util::write_if_changed(&seed, &lock)?;
    }
    Ok(())
}

fn command(command: &mut Command) -> Result<()> {
    let shown = format!("{command:?}");
    let status = command
        .status()
        .with_context(|| format!("starting {shown}"))?;
    if !status.success() {
        bail!("command failed ({status}): {shown}");
    }
    Ok(())
}
