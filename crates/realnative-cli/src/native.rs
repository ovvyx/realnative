//! `realnative build` / `run`: Rust libraries, UniFFI bindings, XCFramework / jniLibs, launching.
use crate::config::App;
use crate::util::write_if_changed;
use anyhow::{Context, Result, bail};
use camino::Utf8PathBuf;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Whether this Mac has an Intel processor. Simulators and emulators run the host's architecture, so
/// development builds follow it. Asked of the hardware, so a CLI running under Rosetta still says no.
pub fn intel_host() -> bool {
    Command::new("sysctl")
        .args(["-n", "hw.optional.arm64"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() != "1")
        .unwrap_or(cfg!(target_arch = "x86_64"))
}

/// The UniFFI version this CLI generates bindings with; the app must use the same one.
pub const UNIFFI_VERSION: &str = "0.32.2";

#[derive(Default)]
pub struct BuildOptions {
    pub release: bool,
    /// iOS: also build the device slice (always on for release).
    pub device: bool,
    /// Android development builds: the ABI of the phone they go to, when it is not arm64 (a 32-bit
    /// phone); release builds make every ABI anyway.
    pub android_abi: Option<String>,
}

/// The app's Xcode project in `native/ios`: its name (`Wortkarten` for `Wortkarten.xcodeproj`), also
/// the name of its app target and shared scheme. Any name works; there must be exactly one project.
pub fn ios_project(root: &Path) -> Result<String> {
    let dir = root.join("native/ios");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .with_context(|| format!("{}", dir.display()))?
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".xcodeproj").map(String::from))
        .collect();
    names.sort();
    match names.as_slice() {
        [one] => Ok(one.clone()),
        [] => bail!("no Xcode project (*.xcodeproj) in {}", dir.display()),
        many => bail!(
            "several Xcode projects in {}: {}; keep the app's one there",
            dir.display(),
            many.iter().map(|n| format!("{n}.xcodeproj")).collect::<Vec<_>>().join(", ")
        ),
    }
}

fn run(cmd: &mut Command) -> Result<()> {
    let shown = format!("{cmd:?}");
    let status = cmd.status().with_context(|| format!("starting {shown}"))?;
    if !status.success() {
        bail!("command failed ({status}): {shown}");
    }
    Ok(())
}

fn output(cmd: &mut Command) -> Result<String> {
    let shown = format!("{cmd:?}");
    let out = cmd.output().with_context(|| format!("starting {shown}"))?;
    if !out.status.success() {
        bail!(
            "command failed: {shown}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn cargo() -> Command {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

fn profile_dir(o: &BuildOptions) -> &'static str {
    if o.release { "release" } else { "debug" }
}

fn check_uniffi_version(app: &App) -> Result<()> {
    let lock = std::fs::read_to_string(app.root.join("Cargo.lock")).unwrap_or_default();
    let found = lock
        .split("[[package]]")
        .find(|p| p.contains("\nname = \"uniffi\"\n"))
        .and_then(|p| {
            p.lines()
                .find_map(|l| l.strip_prefix("version = \""))
                .map(|v| v.trim_end_matches('"').to_string())
        });
    match found {
        Some(v) if v != UNIFFI_VERSION => bail!(
            "app-logic uses uniffi {v}, but this realnative CLI generates bindings with uniffi {UNIFFI_VERSION}; pin `uniffi = \"={UNIFFI_VERSION}\"`"
        ),
        _ => Ok(()),
    }
}

/// Builds app-logic for the host and generates bindings in library mode.
fn bindings(
    app: &App,
    o: &BuildOptions,
    lang: uniffi_bindgen::bindings::TargetLanguage,
    out: &Path,
) -> Result<()> {
    use uniffi_bindgen::bindings::{GenerateOptions, generate};
    let mut c = cargo();
    c.current_dir(&app.root)
        .args(["build", "-q", "-p", "app-logic", "--lib"]);
    if o.release {
        c.arg("--release");
    }
    run(&mut c)?;
    check_uniffi_version(app)?;
    let lib = app.logic_lib_name()?;
    let ext = if cfg!(target_os = "macos") {
        "dylib"
    } else {
        "so"
    };
    let source = app
        .root
        .join(format!("target/{}/lib{lib}.{ext}", profile_dir(o)));
    let _ = std::fs::remove_dir_all(out);
    std::fs::create_dir_all(out)?;
    // `generate` runs `cargo metadata` in the current directory.
    let cwd = std::env::current_dir()?;
    std::env::set_current_dir(&app.root)?;
    let result = generate(GenerateOptions {
        languages: vec![lang],
        source: Utf8PathBuf::from_path_buf(source)
            .map_err(|p| anyhow::anyhow!("non-UTF-8 path {}", p.display()))?,
        out_dir: Utf8PathBuf::from_path_buf(out.to_path_buf())
            .map_err(|p| anyhow::anyhow!("non-UTF-8 path {}", p.display()))?,
        config_override: None,
        format: false,
        // All UniFFI crates linked into the library: app-logic and native module contract crates.
        crate_filter: None,
        metadata_no_deps: false,
    });
    std::env::set_current_dir(cwd)?;
    result.context("generating UniFFI bindings")
}

/// Rust library names of the framework modules the app uses.
fn framework_module_libs(app: &App) -> Vec<String> {
    crate::modules::discover(app, &mut vec![])
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.framework)
        .filter_map(|m| m.lib_name)
        .collect()
}

pub fn build_ios(app: &App, o: &BuildOptions) -> Result<()> {
    let stage = app.root.join("target/realnative/ios");
    let device = o.device || o.release;
    // The simulator slice is the host's: arm64 on Apple silicon, x86_64 on an Intel Mac.
    let mut targets = vec![if intel_host() { "x86_64-apple-ios" } else { "aarch64-apple-ios-sim" }];
    if device {
        targets.push("aarch64-apple-ios");
    }
    let mut c = cargo();
    c.current_dir(&app.root)
        // C code in dependencies (SQLite) is compiled for the app's minimum iOS, not the SDK's.
        .env("IPHONEOS_DEPLOYMENT_TARGET", &app.config.ios.min_version)
        .args(["build", "-q", "-p", "app-logic", "--lib"]);
    for t in &targets {
        c.args(["--target", t]);
    }
    if o.release {
        c.arg("--release");
    }
    run(&mut c)?;

    let b = stage.join("bindings");
    bindings(app, o, uniffi_bindgen::bindings::TargetLanguage::Swift, &b)?;
    let lib = app.logic_lib_name()?;
    // One XCFramework for the single Rust library; every UniFFI crate contributes a C header and a
    // clang module, combined into one module.modulemap.
    let headers = stage.join("headers");
    let _ = std::fs::remove_dir_all(&headers);
    std::fs::create_dir_all(&headers)?;
    let mut modulemap = String::new();
    let mut swift_files = vec![];
    // Framework modules ship their own bindings (in the RealNative package); the app's library still
    // contains their Rust code, linked from those bindings.
    let shipped = framework_module_libs(app);
    for e in sorted_files(&b)? {
        let name = e.file_name().unwrap().to_string_lossy().to_string();
        let stem = name.split('.').next().unwrap_or_default();
        if shipped.iter().any(|l| stem == l || stem == format!("{l}FFI")) {
            continue;
        }
        if name.ends_with(".h") {
            std::fs::copy(&e, headers.join(&name))?;
        } else if name.ends_with(".modulemap") {
            modulemap.push_str(&std::fs::read_to_string(&e)?);
            modulemap.push('\n');
        } else if name.ends_with(".swift") {
            swift_files.push(e);
        }
    }
    std::fs::write(headers.join("module.modulemap"), modulemap)?;

    let pkg = app.generated().join("ios/AppLogic");
    // Created in the stage, then synced: an unchanged library keeps its timestamp, and the package
    // directory Xcode watches never disappears.
    let xcf = stage.join("AppLogicFFI.xcframework");
    let _ = std::fs::remove_dir_all(&xcf);
    let mut x = Command::new("xcodebuild");
    x.arg("-create-xcframework");
    for t in &targets {
        x.arg("-library").arg(
            app.root
                .join(format!("target/{t}/{}/lib{lib}.a", profile_dir(o))),
        );
        x.arg("-headers").arg(&headers);
    }
    x.arg("-output").arg(&xcf);
    output(&mut x)?;
    crate::util::sync_dir(&xcf, &pkg.join("AppLogicFFI.xcframework"))?;
    // All crates' Swift bindings compile into the one `AppLogic` module (verified: no name clashes).
    let src = pkg.join("Sources/AppLogic");
    let keep: Vec<_> = swift_files
        .iter()
        .map(|p| p.file_name().unwrap().to_owned())
        .collect();
    if let Ok(rd) = std::fs::read_dir(&src) {
        for e in rd.flatten().filter(|e| !keep.contains(&e.file_name())) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    for f in &swift_files {
        write_if_changed(&src.join(f.file_name().unwrap()), &std::fs::read(f)?)?;
    }
    Ok(())
}

fn sorted_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file())
        .collect();
    v.sort();
    Ok(v)
}

pub fn android_sdk() -> Result<PathBuf> {
    let candidates = [
        std::env::var_os("ANDROID_HOME").map(PathBuf::from),
        std::env::var_os("ANDROID_SDK_ROOT").map(PathBuf::from),
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Android/sdk")),
    ];
    candidates
        .into_iter()
        .flatten()
        .find(|p| p.join("platform-tools").is_dir())
        .context("Android SDK not found: set ANDROID_HOME")
}

fn ndk_home(sdk: &Path) -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("ANDROID_NDK_HOME") {
        return Ok(p.into());
    }
    let mut v: Vec<PathBuf> = std::fs::read_dir(sdk.join("ndk"))
        .context("no NDK in the Android SDK")?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    v.sort_by_key(|p| {
        p.file_name()
            .unwrap()
            .to_string_lossy()
            .split('.')
            .map(|n| n.parse::<u32>().unwrap_or(0))
            .collect::<Vec<_>>()
    });
    v.pop()
        .context("no NDK installed (Android Studio → SDK Manager → NDK)")
}

/// A JDK for Gradle: `JAVA_HOME` if valid, otherwise Android Studio's bundled JBR.
pub fn java_home() -> Option<PathBuf> {
    let valid = |p: &Path| p.join("bin/java").is_file();
    if let Some(p) = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .filter(|p| valid(p))
    {
        return Some(p);
    }
    ["/Applications/Android Studio.app/Contents/jbr/Contents/Home"]
        .iter()
        .map(PathBuf::from)
        .find(|p| valid(p))
}

pub fn build_android(app: &App, o: &BuildOptions) -> Result<()> {
    let sdk = android_sdk()?;
    let logic = app.generated().join("android/logic/src/main");
    // Libraries of ABIs this build does not make would not match the new bindings.
    let _ = std::fs::remove_dir_all(logic.join("jniLibs"));
    let mut c = cargo();
    c.current_dir(&app.root)
        .env("ANDROID_NDK_HOME", ndk_home(&sdk)?)
        .arg("ndk");
    // Development builds: the devices and emulators in use (arm64; on an Intel Mac the emulator is
    // x86_64, so that too). Release builds: every ABI the Play Store serves, 32-bit phones
    // (armeabi-v7a, x86) included, since minSdk 24 reaches them.
    // A phone with another ABI (a 32-bit one): its own, so the app it runs has its library.
    let mut abis: Vec<&str> = if o.release {
        vec!["armeabi-v7a", "arm64-v8a", "x86", "x86_64"]
    } else if intel_host() {
        vec!["arm64-v8a", "x86_64"]
    } else {
        vec!["arm64-v8a"]
    };
    if let Some(a) = o.android_abi.as_deref().filter(|a| !o.release && !abis.contains(a)) {
        abis.push(a);
    }
    for abi in &abis {
        c.args(["-t", abi]);
    }
    c.args([
            "--platform",
            &app.config.android.min_sdk.to_string(),
            "-o",
        ])
        .arg(logic.join("jniLibs"))
        .args(["build", "-q", "-p", "app-logic", "--lib"]);
    if o.release {
        c.arg("--release");
    }
    run(&mut c).context(
        "building the Android library (is cargo-ndk installed? `cargo install cargo-ndk --locked`)",
    )?;
    let kotlin = logic.join("kotlin");
    bindings(app, o, uniffi_bindgen::bindings::TargetLanguage::Kotlin, &kotlin)?;
    // Framework modules ship their Kotlin bindings in their Gradle modules.
    for l in framework_module_libs(app) {
        let _ = std::fs::remove_dir_all(kotlin.join("uniffi").join(l));
    }
    let lp = app.root.join("native/android/local.properties");
    if !lp.exists() {
        std::fs::write(&lp, format!("sdk.dir={}\n", sdk.display()))?;
    }
    Ok(())
}

// ---------------- run ----------------

/// A simulator that runs the app (its iOS at least `min`, e.g. "18.0"): the one asked for, else a
/// booted iPhone, else the iPhone with the newest iOS.
fn pick_simulator(requested: Option<&str>, min: &str) -> Result<(String, bool)> {
    let min: Vec<u32> = min.split('.').filter_map(|n| n.parse().ok()).collect();
    let json =
        output(Command::new("xcrun").args(["simctl", "list", "devices", "available", "--json"]))?;
    let v: serde_json::Value = serde_json::from_str(&json)?;
    let mut all = vec![];
    for (runtime, devices) in v["devices"].as_object().into_iter().flatten() {
        if !runtime.contains("iOS") {
            continue;
        }
        let ver: Vec<u32> = runtime
            .rsplit("iOS-")
            .next()
            .unwrap_or("")
            .split('-')
            .filter_map(|n| n.parse().ok())
            .collect();
        for d in devices.as_array().into_iter().flatten() {
            all.push((
                ver.clone(),
                d["name"].as_str().unwrap_or("").to_string(),
                d["udid"].as_str().unwrap_or("").to_string(),
                d["state"] == "Booted",
            ));
        }
    }
    let found = match requested {
        Some(r) => all.into_iter().find(|d| d.1 == r || d.2 == r),
        None => {
            // A booted simulator with an older iOS cannot run the app.
            let iphones = all.into_iter().filter(|d| d.1.starts_with("iPhone") && d.0 >= min);
            let mut v: Vec<_> = iphones.collect();
            v.sort_by(|a, b| (a.3, &a.0).cmp(&(b.3, &b.0)));
            v.pop()
        }
    };
    let d = found.with_context(|| {
        format!(
            "no matching iOS simulator with iOS {} or later (see `xcrun simctl list devices available`)",
            min.iter().map(u32::to_string).collect::<Vec<_>>().join(".")
        )
    })?;
    Ok((d.2, d.3))
}

pub fn run_ios(app: &App, screen: Option<&str>, simulator: Option<&str>) -> Result<()> {
    build_ios(
        app,
        &BuildOptions::default(),
    )?;
    let (udid, booted) = pick_simulator(simulator, &app.config.ios.min_version)?;
    if !booted {
        run(Command::new("xcrun").args(["simctl", "boot", &udid]))?;
    }
    run(Command::new("xcrun")
        .args(["simctl", "bootstatus", &udid, "-b"])
        .stdout(std::process::Stdio::null()))?;
    let dd = app.root.join("target/realnative/xcode");
    let project = ios_project(&app.root)?;
    run(Command::new("xcodebuild")
        .current_dir(app.root.join("native/ios"))
        .args(["build", "-quiet", "-project"])
        .arg(format!("{project}.xcodeproj"))
        .args([
            "-scheme",
            &project,
            "-configuration",
            "Debug",
            "-destination",
        ])
        .arg(format!("id={udid},arch={}", if intel_host() { "x86_64" } else { "arm64" }))
        .arg("-derivedDataPath")
        .arg(&dd)
        // Signed ad hoc ("Sign to Run Locally"): unsigned simulator apps get no Keychain
        // (errSecMissingEntitlement), so secure storage would fail. No team or profile needed.
        .args(["CODE_SIGN_STYLE=Manual", "CODE_SIGN_IDENTITY=-", "DEVELOPMENT_TEAM=", "PROVISIONING_PROFILE_SPECIFIER="]))?;
    let app_path = dd.join(format!("Build/Products/Debug-iphonesimulator/{project}.app"));
    run(Command::new("xcrun")
        .args(["simctl", "install", &udid])
        .arg(&app_path))?;
    let mut l = Command::new("xcrun");
    l.args([
        "simctl",
        "launch",
        "--terminate-running-process",
        &udid,
        app.config.ios_bundle_id(),
    ]);
    if let Some(s) = screen {
        l.args(["-rn-screen", s]);
    }
    run(&mut l)
}

/// Builds, installs and starts the app on Android: the emulator by default (a phone is never touched
/// unless asked for), a phone with `device` (`Some("")`: the one connected; `Some(serial)`: that one).
pub fn run_android(app: &App, screen: Option<&str>, device: Option<&str>, release: bool) -> Result<()> {
    let adb = android_sdk()?.join("platform-tools/adb");
    let serial = pick_android_device(&adb, device)?;
    // A phone's own ABI: a development build otherwise makes arm64 only, which a 32-bit phone
    // (armeabi-v7a, still sold with Android Go) cannot load.
    let android_abi = (!release && !serial.starts_with("emulator-"))
        .then(|| output(Command::new(&adb).args(["-s", &serial, "shell", "getprop", "ro.product.cpu.abi"])).ok())
        .flatten()
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty());
    build_android(
        app,
        &BuildOptions {
            release,
            android_abi,
            ..Default::default()
        },
    )?;
    // A freshly started emulator is listed before it can install packages.
    for _ in 0..120 {
        let booted = output(Command::new(&adb).args(["-s", &serial, "shell", "getprop", "sys.boot_completed"]))
            .unwrap_or_default();
        if booted.trim() == "1" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    let task = if release { ":app:installRelease" } else { ":app:installDebug" };
    let mut g = Command::new("./gradlew");
    g.current_dir(app.root.join("native/android"))
        .env("ANDROID_SERIAL", &serial)
        .args(["-q", task]);
    if let Some(j) = java_home() {
        g.env("JAVA_HOME", j);
    }
    let application_id = app.config.android_application_id();
    if let Err(e) = run(&mut g) {
        // Gradle has no install task for a build type without signing.
        let unsigned = if release {
            "\n\nIf Gradle reports that task 'installRelease' was not found, the release build is not signed: add\n\
             `signingConfig = signingConfigs.getByName(\"debug\")` (or your own key) to `buildTypes { release { .. } }`\n\
             in native/android/app/build.gradle.kts."
        } else {
            ""
        };
        bail!(
            "{e:#}\n\nIf the install failed with INSTALL_FAILED_UPDATE_INCOMPATIBLE, a version signed with another key is installed\n\
             (from the store, or the other of debug / release). Uninstalling it deletes its data:\n  \
             adb -s {serial} uninstall {application_id}{unsigned}"
        );
    }
    let c = &app.config.app;
    let mut a = Command::new(&adb);
    a.args([
        "-s",
        &serial,
        "shell",
        "am",
        "start",
        "-S",
        "-n",
        &format!("{application_id}/{}.MainActivity", c.kotlin_package),
    ]);
    if let Some(s) = screen {
        a.args(["--es", "rn-screen", s]);
    }
    run(&mut a)?;
    println!("started on {serial}");
    Ok(())
}

/// The serial to install on. Without `device`: a running emulator. With it: the USB phone (the only
/// one connected, or the named one).
fn pick_android_device(adb: &Path, device: Option<&str>) -> Result<String> {
    let listed = |adb: &Path| -> Result<Vec<(String, String)>> {
        Ok(output(Command::new(adb).arg("devices"))?
            .lines()
            .skip(1)
            .filter_map(|l| l.split_once('\t'))
            .map(|(s, st)| (s.to_string(), st.trim().to_string()))
            .collect())
    };
    let mut all = listed(adb)?;
    if all.iter().any(|(s, st)| s.starts_with("emulator-") && st == "offline") && device.is_none() {
        // An emulator that is still starting is listed as `offline`.
        run(Command::new(adb).args(["wait-for-device"]))?;
        all = listed(adb)?;
    }
    let ready: Vec<&String> = all.iter().filter(|(_, st)| st == "device").map(|(s, _)| s).collect();
    let unauthorized = all.iter().any(|(_, st)| st == "unauthorized");
    match device {
        None => ready
            .iter()
            .find(|s| s.starts_with("emulator-"))
            .map(|s| s.to_string())
            .ok_or_else(|| anyhow::anyhow!(
                "no running emulator (start one, e.g. `emulator -avd <name>`); for a phone connected by USB: `realnative run android --device`"
            )),
        Some("") => {
            let phones: Vec<&&String> = ready.iter().filter(|s| !s.starts_with("emulator-")).collect();
            match phones.as_slice() {
                [one] => Ok(one.to_string()),
                [] if unauthorized => bail!("the phone has not allowed USB debugging yet: confirm the prompt on its screen"),
                [] => bail!("no phone connected (USB debugging on, cable plugged in? `adb devices` lists it)"),
                many => bail!(
                    "several phones connected: `--device <serial>` with one of {}",
                    many.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
                ),
            }
        }
        Some(serial) => ready
            .iter()
            .find(|s| s.as_str() == serial)
            .map(|s| s.to_string())
            .ok_or_else(|| anyhow::anyhow!("{serial} is not connected (`adb devices`)")),
    }
}

/// The Swift files of the generated package (`generated/ios`), relative to it.
pub fn swift_sources(app: &App) -> Vec<String> {
    let root = app.generated().join("ios");
    let mut v: Vec<String> = crate::util::files(&root)
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "swift"))
        .filter_map(|p| p.strip_prefix(&root).ok().map(|r| r.display().to_string()))
        .collect();
    v.sort();
    v
}

/// Xcode lists a package's source files when a build starts, before the scheme's pre-action
/// generates them: a screen added or removed is missing from this build ("cannot find
/// `NewScreen` in scope") and is there in the next one. `generated/realnative-build.newfiles` says
/// so (the app's "RealNative" build phase stops with that message); it is removed by a build that
/// adds or removes none.
pub fn mark_new_sources(app: &App, before: &[String]) -> Result<()> {
    let marker = app.generated().join("realnative-build.newfiles");
    let after = swift_sources(app);
    if after == before {
        let _ = std::fs::remove_file(&marker);
        return Ok(());
    }
    let added: Vec<&String> = after.iter().filter(|f| !before.contains(f)).collect();
    let removed: Vec<&String> = before.iter().filter(|f| !after.contains(f)).collect();
    let mut text = String::new();
    for f in &added {
        text.push_str(&format!("+ {f}\n"));
    }
    for f in &removed {
        text.push_str(&format!("- {f}\n"));
    }
    std::fs::write(&marker, &text)?;
    // Xcode compiles the package as it listed it: files added now are missing, and calls to them fail
    // ("cannot find .. in scope"). The note says why, among those errors; the next build lists the
    // files again and generates the note empty.
    if !added.is_empty() {
        let names: Vec<String> = added.iter().map(|f| f.rsplit('/').next().unwrap_or(f).to_string()).collect();
        let note = format!(
            "// @generated by realnative — do not edit.\n#error(\"RealNative generated new files ({}) that Xcode lists from the next build on: build again (no clean needed).\")\n",
            names.join(", ")
        );
        let out = app.generated();
        std::fs::write(out.join(crate::generate::BUILD_NOTE), &note)?;
        // The manifest takes the note as generated (not a hand edit).
        let mp = out.join(crate::generate::MANIFEST);
        if let Ok(t) = std::fs::read_to_string(&mp)
            && let Ok(mut m) = serde_json::from_str::<std::collections::BTreeMap<String, String>>(&t)
        {
            m.insert(crate::generate::BUILD_NOTE.into(), crate::util::hash(note.as_bytes()));
            std::fs::write(&mp, serde_json::to_string_pretty(&m)? + "\n")?;
        }
    }
    Ok(())
}
