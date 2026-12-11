//! `realnative`: create apps, check UI, generate SwiftUI/Compose, build and run.
mod add;
mod check;
mod config;
mod dev;
mod framework;
mod generate;
mod identity;
mod kotlin;
mod l10n;
mod modules;
mod native;
mod new;
mod swift;
mod util;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "realnative",
    version,
    about = "Write native iOS/Android apps once in Rust."
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
enum Platform {
    Ios,
    Android,
}

#[derive(Subcommand)]
enum DevCmd {
    /// Regenerate `modules/*/bindings` (UniFFI bindings shipped with the modules).
    ModuleBindings {
        /// Only compare with the shipped bindings; fail if they are out of date.
        #[arg(long)]
        check: bool,
    },
    /// Copy the framework files the CLI embeds into `crates/realnative-cli/assets` (before
    /// `cargo publish -p realnative-cli`).
    PackageAssets,
}

#[derive(Subcommand)]
enum Cmd {
    /// Framework maintenance (run in the framework checkout).
    #[command(hide = true)]
    Dev {
        #[command(subcommand)]
        what: DevCmd,
    },
    /// Create a new app (Rust crates + iOS and Android host projects).
    New {
        path: PathBuf,
        /// PascalCase app name (default: from the directory name).
        #[arg(long)]
        name: Option<String>,
        /// Bundle id / applicationId (default: com.example.<name>).
        #[arg(long)]
        bundle_id: Option<String>,
        /// Local RealNative checkout (default: the one this CLI was built from).
        #[arg(long)]
        framework: Option<PathBuf>,
    },
    /// How to use a platform module of the framework (http, storage, ...): prints the dependency
    /// line and the adapters to pass. Writes nothing.
    Add {
        /// Module name; omit to list the framework's modules.
        module: Option<String>,
    },
    /// Validate UI, view-model types and localization keys.
    Check {
        /// Machine-readable diagnostics.
        #[arg(long)]
        json: bool,
    },
    /// Generate SwiftUI/Compose sources and host hooks into generated/.
    Generate {
        /// Discard hand edits in generated files.
        #[arg(long)]
        force: bool,
    },
    /// Build the Rust library and bindings for a platform (runs `generate` first).
    Build {
        platform: Platform,
        #[arg(long)]
        release: bool,
        /// iOS: also build the device slice (always on with --release).
        #[arg(long)]
        device: bool,
    },
    /// Build, install and launch on a simulator/emulator; optionally open a screen directly.
    Run {
        platform: Platform,
        #[arg(long)]
        screen: Option<String>,
        /// iOS simulator name or UDID (default: booted or newest iPhone).
        #[arg(long)]
        simulator: Option<String>,
        /// Android: a phone connected by USB instead of the emulator; with a serial (`adb devices`),
        /// that one.
        #[arg(long, num_args = 0..=1, default_missing_value = "")]
        device: Option<String>,
        /// Android: the release build (optimized library for every ABI, the project's signing).
        #[arg(long)]
        release: bool,
    },
    /// Compare element frames dumped by the iOS and Android layout-identity UI tests.
    Identity {
        ios: PathBuf,
        android: PathBuf,
        /// Allowed difference in points (= dp). The default allows Compose's pixel grid: text heights are
        /// rounded up to whole pixels and edges to the nearest one, up to 2 px between neighbours
        /// (0.76 dp at 2.625x).
        #[arg(long, default_value_t = 0.8)]
        tolerance: f64,
    },
}

fn main() {
    if let Err(e) = real_main() {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<()> {
    let cli = Cli::parse();
    let here = std::env::current_dir()?;
    match cli.command {
        Cmd::New {
            path,
            name,
            bundle_id,
            framework,
        } => {
            let name = name.unwrap_or_else(|| {
                let base = path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                util::pascal(&base.replace('-', "_"))
            });
            let bundle_id =
                bundle_id.unwrap_or_else(|| format!("com.example.{}", name.to_lowercase()));
            let framework = framework.or_else(new::default_framework);
            new::new_app(&new::NewOptions {
                dest: path.clone(),
                name: name.clone(),
                bundle_id,
                framework,
            })?;
            // The generated packages exist from the start: Xcode and Android Studio resolve them
            // when the project is opened, before any build step could write them.
            generate::generate(&config::App::discover(&path)?, false)?;
            println!(
                "created {name} in {}\nnext: cd {} && realnative run ios --screen counter (or open native/ios / native/android)",
                path.display(),
                path.display()
            );
        }
        Cmd::Dev { what: DevCmd::ModuleBindings { check } } => {
            dev::module_bindings(&framework::checkout().context("run in a RealNative checkout")?, check)?
        }
        Cmd::Dev { what: DevCmd::PackageAssets } => {
            let assets = framework::package_assets(&framework::checkout().context("run in a RealNative checkout")?)?;
            println!("framework files copied to {}", assets.display());
        }
        Cmd::Add { module } => match module {
            None => println!(
                "framework modules: {}",
                add::list(&framework::default_root()?).join(", ")
            ),
            Some(m) => {
                let app = config::App::discover(&here)?;
                println!("{}", add::add(&app, &m)?);
            }
        },
        Cmd::Check { json } => {
            let app = config::App::discover(&here)?;
            let a = check::analyze(&app)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&a.diagnostics)?);
            } else {
                for d in &a.diagnostics {
                    eprintln!("{d}");
                }
                if a.diagnostics.is_empty() {
                    println!("ok: {} screen(s)", a.screens.len());
                }
            }
            if !a.diagnostics.is_empty() {
                std::process::exit(1);
            }
        }
        Cmd::Generate { force } => {
            let app = config::App::discover(&here)?;
            let o = generate::generate(&app, force)?;
            println!(
                "generated: {} written, {} unchanged, {} removed",
                o.written, o.unchanged, o.removed
            );
        }
        Cmd::Build {
            platform,
            release,
            device,
        } => {
            let app = config::App::discover(&here)?;
            let before = native::swift_sources(&app);
            generate::generate(&app, false)?;
            let o = native::BuildOptions {
                release,
                device,
                ..Default::default()
            };
            match platform {
                Platform::Ios => native::build_ios(&app, &o)?,
                Platform::Android => native::build_android(&app, &o)?,
            }
            if matches!(platform, Platform::Ios) {
                native::mark_new_sources(&app, &before)?;
            }
            println!(
                "built {} for {}",
                app.config.app.name,
                if matches!(platform, Platform::Ios) {
                    "iOS"
                } else {
                    "Android"
                }
            );
            if matches!(platform, Platform::Android) {
                // The app's native libraries and generated code; the APK / bundle is Gradle's.
                let build = if release { "Release" } else { "Debug" };
                let kind = build.to_lowercase();
                println!(
                    "the APK and bundle come from Gradle (native/android):\n  \
                     ./gradlew :app:assemble{build}  -> app/build/outputs/apk/{kind}/app-{kind}.apk\n  \
                     ./gradlew :app:bundle{build}    -> app/build/outputs/bundle/{kind}/app-{kind}.aab\n\
                     to build and install on a USB phone: realnative run android --device{}",
                    if release { " --release" } else { "" }
                );
            }
        }
        Cmd::Run {
            platform,
            screen,
            simulator,
            device,
            release,
        } => {
            let app = config::App::discover(&here)?;
            generate::generate(&app, false)?;
            match platform {
                Platform::Ios => {
                    if device.is_some() || release {
                        anyhow::bail!("`--device` and `--release` are for Android; for an iPhone, run from Xcode");
                    }
                    native::run_ios(&app, screen.as_deref(), simulator.as_deref())?
                }
                Platform::Android => native::run_android(&app, screen.as_deref(), device.as_deref(), release)?,
            }
        }
        Cmd::Identity {
            ios,
            android,
            tolerance,
        } => identity::run(&ios, &android, tolerance)?,
    }
    Ok(())
}
