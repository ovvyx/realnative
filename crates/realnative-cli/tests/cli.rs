//! End-to-end tests of `realnative new/check/generate` (no toolchains needed).
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn rn(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_realnative"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn new_app(tmp: &Path) -> PathBuf {
    let app = tmp.join("demo");
    let out = rn(
        tmp,
        &[
            "new",
            "demo",
            "--name",
            "Demo",
            "--bundle-id",
            "com.example.demo",
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    app
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

#[test]
fn generated_code_matches_snapshots() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let out = rn(&app, &["generate"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let files = [
        (
            "generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift",
            "CounterScreen.swift",
        ),
        (
            "generated/ios/UI/Sources/RealNativeApp/RealNativeRoot.swift",
            "RealNativeRoot.swift",
        ),
        (
            "generated/ios/UI/Sources/RealNativeApp/Resources/Localizable.xcstrings",
            "Localizable.xcstrings",
        ),
        (
            "generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt",
            "CounterScreen.kt",
        ),
        (
            "generated/android/ui/src/main/kotlin/com/example/demo/ui/RealNativeRoot.kt",
            "RealNativeRoot.kt",
        ),
        (
            "generated/android/ui/src/main/res/values/strings.xml",
            "strings.xml",
        ),
        (
            "generated/ios/UI/Sources/RealNativeApp/Components.swift",
            "Components.swift",
        ),
        (
            "generated/android/ui/src/main/kotlin/com/example/demo/ui/Components.kt",
            "Components.kt",
        ),
    ];
    let snap_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    for (generated, snap) in files {
        let actual = read(&app.join(generated));
        let snap_path = snap_dir.join(snap);
        if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
            std::fs::write(&snap_path, &actual).unwrap();
        }
        assert_eq!(
            actual,
            read(&snap_path),
            "{generated} differs from tests/snapshots/{snap} (UPDATE_SNAPSHOTS=1 to accept)"
        );
    }
}

#[test]
fn generation_is_deterministic_and_incremental() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    assert!(rn(&app, &["generate"]).status.success());
    let snapshot = |app: &Path| {
        let mut v = vec![];
        for e in walk(&app.join("generated")) {
            v.push((
                e.clone(),
                std::fs::read(&e).unwrap(),
                std::fs::metadata(&e).unwrap().modified().unwrap(),
            ));
        }
        v
    };
    let first = snapshot(&app);
    let out = rn(&app, &["generate"]);
    assert!(
        String::from_utf8_lossy(&out.stdout).contains(" 0 written"),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let second = snapshot(&app);
    assert_eq!(
        first, second,
        "second run must not change bytes or timestamps"
    );
}

#[test]
fn desktop_targets_generate_independently_and_protect_their_sources() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let mobile_manifest = app.join("generated/.realnative-manifest");
    let mobile_before = read(&mobile_manifest);
    for platform in ["linux-gtk", "linux-qt"] {
        let out = rn(&app, &["generate", "--platform", platform]);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }

    let gtk = app.join("generated/linux-gtk");
    let qt = app.join("generated/linux-qt");
    let gtk_screen = read(&gtk.join("app.rs"));
    assert_eq!(gtk_screen, read(&qt.join("app.rs")));
    assert!(gtk_screen.contains("&vm.greeting"));
    assert!(gtk_screen.contains("vm.can_reset"));
    assert!(gtk_screen.contains("rn_app_logic::CounterEvent::Increment"));
    assert!(gtk_screen.contains("Action::Toggle(0)"));
    assert!(read(&gtk.join("widgets.cpp")).contains("gtk_button_new"));
    assert!(read(&qt.join("widgets.cpp")).contains("new QPushButton"));
    assert_eq!(read(&mobile_manifest), mobile_before);

    std::fs::write(qt.join("app.rs"), "// changed by hand\n").unwrap();
    assert!(rn(&app, &["generate"]).status.success());
    assert!(rn(&app, &["generate", "--platform", "linux-gtk"]).status.success());
    let out = rn(&app, &["generate", "--platform", "linux-qt"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("generated/linux-qt/app.rs: edited"));
    assert!(rn(&app, &["generate", "--platform", "linux-qt", "--force"]).status.success());
    assert_eq!(read(&qt.join("app.rs")), gtk_screen);
}

#[test]
fn desktop_generation_reports_unsupported_ui() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    let source = read(&ui).replace(
        ".hit_slop(theme::HIT_SLOP)",
        ".on_long_press(details.toggle())",
    );
    std::fs::write(ui, source).unwrap();
    let out = rn(&app, &["generate", "--platform", "linux-gtk", "--screen", "counter"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("long presses"));
    assert!(!app.join("generated/linux-gtk").exists());
    assert!(rn(&app, &["generate"]).status.success());
}

#[test]
fn desktop_generates_native_input_and_keyed_list_events() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let logic = app.join("app-logic/src/lib.rs");
    let src = read(&logic)
        .replace(
            "pub can_reset: bool,",
            "pub can_reset: bool,\n    pub rows: Vec<Row>,\n    pub fraction: f64,",
        )
        .replace(
            "can_reset: c != 0,",
            "can_reset: c != 0,\n            rows: vec![],\n            fraction: 0.5,",
        )
        .replace(
            "    Increment,",
            "    Increment,\n    Pick(String),\n    Changed(String),",
        )
        .replace(
            "CounterEvent::Reset => *c = 0,",
            "CounterEvent::Reset => *c = 0,\n                CounterEvent::Pick(_) | CounterEvent::Changed(_) => {},",
        );
    std::fs::write(
        logic,
        src + "\n#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct Row { pub id: String, pub label: String }\n",
    )
    .unwrap();
    std::fs::write(
        app.join("app-ui/src/lib.rs"),
        r#"use app_logic::{CounterEvent, CounterVm};
use realnative::prelude::*;

#[rn::screen(logic = Counter)]
pub fn counter(vm: &CounterVm, ui: &Ui<CounterEvent>) -> View {
    vstack![
        input(&vm.label).on_change(ui.send_with(CounterEvent::Changed)),
        list(&vm.rows, |row| {
            button(&row.label).on_press(ui.send(CounterEvent::Pick(row.id.clone())))
        }).empty(text("No rows")),
        scroll(text("More")).horizontal().shows_indicators(false),
        progress_bar(vm.fraction).height(8.0),
        spinner(),
    ]
}
"#,
    )
    .unwrap();
    for target in ["linux-gtk", "linux-qt"] {
        let out = rn(&app, &["generate", "--platform", target]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let rust = read(&app.join(format!("generated/{target}/app.rs")));
        assert!(rust.contains("Action::Text(rn_app_logic::CounterEvent::Changed)"));
        assert!(rust.contains("rn_row_row.id.to_owned()"));
        assert!(rust.contains("vm.rows.iter()"));
        assert!(rust.contains("props.horizontal = 1; props.indicators = 0"));
        assert!(rust.contains("props.fraction = vm.fraction"));
        assert!(rust.contains("Kind::Spinner"));
    }
}

#[test]
fn strings_xcode_adds_to_the_catalog_do_not_stop_generation() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    assert!(rn(&app, &["generate"]).status.success());
    // Xcode adds string literals of the package's Swift code to the catalog while building.
    let catalog = app.join("generated/ios/UI/Sources/RealNativeApp/Resources/Localizable.xcstrings");
    let original = read(&catalog);
    std::fs::write(&catalog, original.replacen("\"strings\" : {", "\"strings\" : {\n    \"Swipe left\" : {\n\n    },", 1)).unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(read(&catalog), original);
}

#[test]
fn hand_edits_are_detected_and_user_files_are_untouched() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    assert!(rn(&app, &["generate"]).status.success());

    // User-owned host file edited: regeneration keeps it.
    let host = app.join("native/ios/Demo/App.swift");
    let edited_host = read(&host) + "// my change\n";
    std::fs::write(&host, &edited_host).unwrap();

    // Generated file edited by hand: generation refuses.
    let screen = app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift");
    let original = read(&screen);
    std::fs::write(&screen, original.clone() + "// hand edit\n").unwrap();
    let out = rn(&app, &["generate"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("CounterScreen.swift: edited by hand"), "{err}");
    assert!(
        read(&screen).ends_with("// hand edit\n"),
        "the edit must not be silently overwritten"
    );

    // --force discards it.
    assert!(rn(&app, &["generate", "--force"]).status.success());
    assert_eq!(read(&screen), original);
    assert_eq!(read(&host), edited_host);
}

#[test]
fn unknown_tr_key_is_reported_at_the_call_site() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace("tr!(\"counter.reset\")", "tr!(\"counter.missing\")"),
    )
    .unwrap();
    let out = rn(&app, &["check", "--json"]);
    assert!(!out.status.success());
    let diags: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let d = &diags[0];
    assert_eq!(d["file"], "app-ui/src/lib.rs");
    assert_eq!(d["line"], 30);
    assert!(
        d["message"]
            .as_str()
            .unwrap()
            .contains("`counter.missing` is neither a key nor a phrase of locales/en.json")
    );
    // generate refuses as well and writes nothing new
    assert!(!rn(&app, &["generate"]).status.success());
}

#[test]
fn invalid_ui_code_fails_check_with_span() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace("text(&vm.label)", "text(format!(\"{}!\", vm.label))"),
    )
    .unwrap();
    let out = rn(&app, &["check", "--json"]);
    let diags: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(diags[0]["line"], 13);
    assert!(
        diags[0]["message"]
            .as_str()
            .unwrap()
            .contains("move this computation into app-logic")
    );
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            out.extend(walk(&p))
        } else {
            out.push(p)
        }
    }
    out.sort();
    out
}

fn framework() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// An app's own module: a copy of a framework module in `native_modules/` (without the bindings the
/// framework ships), wired into app-logic.
fn own_module(app: &Path, folder: &str, crate_name: &str) {
    let src = framework().join("modules").join(folder);
    let dest = app.join("native_modules").join(folder);
    for f in walk(&src) {
        let rel = f.strip_prefix(&src).unwrap();
        if rel.starts_with("bindings") {
            continue;
        }
        let to = dest.join(rel);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(&f, &to).unwrap();
    }
    let cargo = dest.join("Cargo.toml");
    let fw = framework().join("crates/realnative");
    std::fs::write(&cargo, read(&cargo).replace("../../crates/realnative", fw.to_str().unwrap())).unwrap();
    let p = app.join("app-logic/Cargo.toml");
    std::fs::write(&p, read(&p).replace("uniffi = \"=0.32.2\"", &format!("uniffi = \"=0.32.2\"\n{crate_name} = {{ path = \"../native_modules/{folder}\" }}"))).unwrap();
    use_module(app, &crate_name.replace('-', "_"));
}

/// A framework module the app's logic depends on.
fn framework_module(app: &Path, folder: &str, crate_name: &str) {
    let path = framework().join("modules").join(folder);
    let p = app.join("app-logic/Cargo.toml");
    std::fs::write(&p, read(&p).replace("uniffi = \"=0.32.2\"", &format!("uniffi = \"=0.32.2\"\n{crate_name} = {{ path = \"{}\" }}", path.display()))).unwrap();
    use_module(app, &crate_name.replace('-', "_"));
}

/// App logic names the module's crate (else `check` reports it unused).
fn use_module(app: &Path, lib: &str) {
    let p = app.join("app-logic/src/lib.rs");
    std::fs::write(&p, read(&p) + &format!("\npub use {lib};\n")).unwrap();
}

#[test]
fn a_module_app_logic_never_uses_is_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let p = app.join("app-logic/Cargo.toml");
    let path = framework().join("modules/clipboard");
    std::fs::write(&p, read(&p).replace("uniffi = \"=0.32.2\"", &format!("uniffi = \"=0.32.2\"\nclipboard = {{ path = \"{}\" }}", path.display()))).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(err.contains("module `clipboard` is a dependency of app-logic but app logic never uses it"), "{err}");
    use_module(&app, "clipboard");
    let out = rn(&app, &["check"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn framework_module_is_linked_from_the_realnative_package() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    // `add` prints the dependency line; nothing is copied.
    let out = rn(&app, &["add", "text_recognition"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("text-recognition = { path = \""));
    assert!(!app.join("native_modules").exists());

    framework_module(&app, "text_recognition", "text-recognition");
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let root = read(&app.join("generated/ios/UI/Sources/RealNativeApp/RealNativeRoot.swift"));
    assert!(root.contains("@_exported import TextRecognition"));
    assert!(root.contains("public init(textRecognizer: any TextRecognizer)"));
    assert!(root.contains("installTextRecognizer(implementation: platform.textRecognizer)"));
    let pkg = read(&app.join("generated/ios/Package.swift"));
    assert!(pkg.contains("name: \"Generated\""), "{pkg}");
    assert!(pkg.contains(".product(name: \"TextRecognition\", package: \"realnative\")"), "{pkg}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/RealNativeRoot.kt"));
    assert!(kt.contains("import uniffi.text_recognition.*") && kt.contains("class Platform(val textRecognizer: TextRecognizer)"));
    let settings = read(&app.join("generated/android/realnative-settings.gradle.kts"));
    assert!(settings.contains("rn(\":realnative-text-recognition\", \"") && settings.contains("/modules/text_recognition\")"), "{settings}");
    assert!(read(&app.join("generated/android/ui/build.gradle.kts")).contains("api(project(\":realnative-text-recognition\"))"));
}

#[test]
fn a_module_with_its_own_package_and_background_modes_is_wired_in() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    framework_module(&app, "firebase_push", "firebase-push");
    // Push needs the `aps-environment` entitlement (no push token without it): asked for until the
    // app target has an entitlements file with it.
    let err = String::from_utf8_lossy(&rn(&app, &["generate"]).stderr).to_string();
    assert!(err.contains("module `firebase_push` needs the iOS entitlement `aps-environment`: add an `.entitlements` file"), "{err}");
    let pbx = app.join("native/ios/Demo.xcodeproj/project.pbxproj");
    std::fs::write(&pbx, read(&pbx).replace("PRODUCT_BUNDLE_IDENTIFIER =", "CODE_SIGN_ENTITLEMENTS = Demo/App.entitlements;\n\t\t\t\tPRODUCT_BUNDLE_IDENTIFIER =")).unwrap();
    let ent = app.join("native/ios/Demo/App.entitlements");
    let plist = |keys: &str| format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n{keys}</dict>\n</plist>\n");
    std::fs::write(&ent, plist("")).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["generate"]).stderr).to_string();
    assert!(err.contains("native/ios/Demo/App.entitlements:1:1: module `firebase_push` needs the iOS entitlement `aps-environment`, missing here"), "{err}");
    std::fs::write(&ent, plist("\t<key>aps-environment</key>\n\t<string>development</string>\n")).unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let pkg = read(&app.join("generated/ios/Package.swift"));
    assert!(
        pkg.contains("/modules/firebase_push\")")
            && pkg.contains(".product(name: \"FirebasePushUI\", package: \"firebase_push\")"),
        "{pkg}"
    );
    let plist = read(&app.join("generated/ios/Info.plist"));
    assert!(
        plist.contains("<key>UIBackgroundModes</key>\n\t<array>\n\t\t<string>remote-notification</string>"),
        "{plist}"
    );
    assert!(read(&app.join("generated/ios/RealNative.xcconfig"))
        .contains("INFOPLIST_FILE = $(SRCROOT)/../../generated/ios/Info.plist"));
    let manifest = read(&app.join("generated/android/ui/src/main/AndroidManifest.xml"));
    assert!(manifest.contains("android.permission.POST_NOTIFICATIONS"), "{manifest}");
}

#[test]
fn app_module_is_wired_into_both_platforms() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    own_module(&app, "text_recognition", "text-recognition");
    // The contract crate must be a dependency of app-logic.
    let cargo = app.join("app-logic/Cargo.toml");
    let wired = read(&cargo);
    std::fs::write(&cargo, wired.replace("text-recognition = { path = \"../native_modules/text_recognition\" }", "")).unwrap();
    let out = rn(&app, &["check"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("add it to app-logic"));
    std::fs::write(&cargo, wired).unwrap();

    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    // The app's module package depends on `Generated`; the host links it (no re-export, no cycle).
    let root = read(&app.join("generated/ios/UI/Sources/RealNativeApp/RealNativeRoot.swift"));
    assert!(!root.contains("@_exported import TextRecognition"), "{root}");
    assert!(root.contains("installTextRecognizer(implementation: platform.textRecognizer)"));
    assert!(!read(&app.join("generated/ios/Package.swift")).contains("TextRecognition"));
    assert!(read(&app.join("generated/android/realnative-settings.gradle.kts")).contains("rn(\":nm-text_recognition\", \"native_modules/text_recognition\")"));
    assert!(read(&app.join("generated/android/ui/build.gradle.kts")).contains("api(project(\":nm-text_recognition\"))"));
}

#[test]
fn permissions_come_from_module_toml_and_respect_the_host_plist() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    own_module(&app, "text_recognition", "text-recognition");
    let mt = app.join("native_modules/text_recognition/module.toml");
    std::fs::write(&mt, "name = \"text_recognition\"\n\n[permissions]\ncamera = \"Scan words from a photo.\"\nmicrophone = \"Dictate words.\"\n").unwrap();
    assert!(rn(&app, &["generate"]).status.success());
    let xc = read(&app.join("generated/ios/RealNative.xcconfig"));
    assert!(
        xc.contains("INFOPLIST_KEY_NSCameraUsageDescription = Scan words from a photo."),
        "{xc}"
    );
    let manifest = read(&app.join("generated/android/ui/src/main/AndroidManifest.xml"));
    assert!(
        manifest.contains("android.permission.CAMERA")
            && manifest.contains("android.permission.RECORD_AUDIO")
    );

    // A key the user already has in their own Info.plist is not overridden.
    std::fs::write(
        app.join("native/ios/Demo/Info.plist"),
        "<plist><dict><key>NSMicrophoneUsageDescription</key><string>Mine</string></dict></plist>",
    )
    .unwrap();
    assert!(rn(&app, &["generate"]).status.success());
    let xc = read(&app.join("generated/ios/RealNative.xcconfig"));
    assert!(
        !xc.contains("INFOPLIST_KEY_NSMicrophoneUsageDescription"),
        "{xc}"
    );
    assert!(xc.contains("NSMicrophoneUsageDescription: kept from the host Info.plist"));

    // Raw Info.plist keys would be silently ignored by Xcode as build settings → rejected.
    std::fs::write(
        &mt,
        "name = \"text_recognition\"\n\n[ios.info_plist]\nUIBackgroundModes = [\"audio\"]\n",
    )
    .unwrap();
    let out = rn(&app, &["check"]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("unknown field `ios`"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn error_field_named_message_is_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    own_module(&app, "text_recognition", "text-recognition");
    let lib = app.join("native_modules/text_recognition/src/lib.rs");
    std::fs::write(
        &lib,
        read(&lib).replace(
            "Platform { detail: String }",
            "Platform { message: String }",
        ),
    )
    .unwrap();
    let out = rn(&app, &["check", "--json"]);
    let diags: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        diags[0]["file"],
        "native_modules/text_recognition/src/lib.rs"
    );
    assert!(
        diags[0]["message"]
            .as_str()
            .unwrap()
            .contains("must not be named `message`")
    );
}

#[test]
fn async_screen_and_ui_scoped_contract() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    own_module(&app, "photo_picker", "photo-picker");

    // `ui.busy()` with a sync `handle` is a mistake.
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "button(tr!(\"counter.increment\"))",
            "button(tr!(\"counter.increment\")).enabled(!ui.busy())",
        ),
    )
    .unwrap();
    let out = rn(&app, &["check"]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("`ui.busy()` is always false"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let logic = app.join("app-logic/src/lib.rs");
    std::fs::write(
        &logic,
        read(&logic).replace("pub fn handle(", "pub async fn handle("),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(
        swift.contains("let vm = await logic.handle(event: event)"),
        "{swift}"
    );
    assert!(
        swift.contains("CounterScreen(vm: model.vm, busy: model.inFlight > 0, send: model.send)")
    );
    assert!(swift.contains("enabled: !busy, fill: true)"), "{swift}");
    let kt = read(
        &app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"),
    );
    assert!(
        kt.contains("viewModelScope.launch") && kt.contains("enabled = !busy,"),
        "{kt}"
    );

    // UI-scoped contract of an app module: the host passes the module's factory (its package depends
    // on `Generated`); the root view creates the adapter when it appears.
    let root = read(&app.join("generated/ios/UI/Sources/RealNativeApp/RealNativeRoot.swift"));
    assert!(
        root.contains("if let make = RealNative.makePhotoPicker { installPhotoPicker(implementation: make()) }"),
        "{root}"
    );
    assert!(
        root.contains("uninstallPhotoPicker()") && root.contains("photoPicker: @escaping @MainActor () -> any PhotoPicker")
    );
    let kroot = read(
        &app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/RealNativeRoot.kt"),
    );
    assert!(
        kroot.contains("import dev.realnative.nm.photo_picker.rememberPhotoPicker"),
        "{kroot}"
    );
    assert!(
        kroot.contains("val photoPicker = rememberPhotoPicker()")
            && kroot.contains("onDispose { uninstallPhotoPicker() }")
    );
    assert!(kroot.contains("class Platform\n"));

    // A missing factory is reported before any platform build.
    let kt_adapter = app.join("native_modules/photo_picker/android/SystemPhotoPicker.kt");
    std::fs::write(
        &kt_adapter,
        read(&kt_adapter).replace("fun rememberPhotoPicker(", "fun rememberPicker("),
    )
    .unwrap();
    let out = rn(&app, &["check"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains(
        "needs a factory in the Gradle module: `@Composable fun rememberPhotoPicker(): PhotoPicker`"
    ));

    // UI-scoped contract methods must be async.
    let lib = app.join("native_modules/photo_picker/src/lib.rs");
    std::fs::write(
        &lib,
        read(&lib).replace("async fn pick_image", "fn pick_image"),
    )
    .unwrap();
    let out = rn(&app, &["check", "--json"]);
    let diags: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(
        diags
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["file"] == "native_modules/photo_picker/src/lib.rs"
                && d["message"].as_str().unwrap().contains("must be `async`")),
        "{diags}"
    );
}

#[test]
fn component_calls_are_checked() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    let src = read(&ui);
    // Wrong arity and an unmarked function.
    std::fs::write(
        &ui,
        src.replace("note(&vm.details)", "note(&vm.details, &vm.label)")
            + "\npub fn plain() -> View { empty() }\n",
    )
    .unwrap();
    let out = rn(&app, &["check"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("component `note` takes 1 argument(s), 2 given"),
        "{err}"
    );
    std::fs::write(&ui, src.replace("note(&vm.details)", "plain()")).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(
        err.contains("`plain` is not a RealNative component"),
        "{err}"
    );
    // Components cannot read the view model directly.
    std::fs::write(&ui, src.replace("text(body)", "text(&vm.label)")).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(
        err.contains("components get data through their parameters"),
        "{err}"
    );
}

#[test]
fn component_parameter_names_do_not_clash_with_generated_code() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    // `body` (SwiftUI), `modifier` (Compose), `default` / `is` (Swift and Kotlin keywords).
    std::fs::write(
        &ui,
        read(&ui).replace(
            "note(&vm.details)",
            "tag(&vm.details, &vm.label, vm.can_reset, true)",
        ) + "\n#[rn::component]\npub fn tag(body: Str, modifier: Str, default: bool, is: bool) -> View {\n    pressable(text(body).accessibility_label(modifier)).enabled(default && is)\n}\n",
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/Components.swift"));
    assert!(swift.contains("let body_: String") && swift.contains("public init(body body_: String, modifier: String, `default` default_: Bool, `is` is_: Bool"), "{swift}");
    assert!(
        swift.contains("enabled: (default_ && is_)") && swift.contains("RNText(body_,"),
        "{swift}"
    );
    let screen = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(
        screen.contains(
            "TagView(body: vm.details, modifier: vm.label, `default`: vm.canReset, `is`: true"
        ),
        "{screen}"
    );
    let kt =
        read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/Components.kt"));
    assert!(kt.contains("fun TagView(body: String, modifier_: String, default: Boolean, `is`: Boolean, modifier: Modifier = Modifier)"), "{kt}");
    assert!(kt.contains("label = modifier_"), "{kt}");
}

#[test]
fn routes_are_checked_against_logic_constructors() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let logic = app.join("app-logic/src/lib.rs");
    // A second screen whose logic takes (id: String, n: i64).
    std::fs::write(
        &logic,
        read(&logic)
            + r#"
#[derive(uniffi::Object)]
pub struct Detail;
#[uniffi::export]
impl Detail {
    #[uniffi::constructor]
    pub fn new(id: String, n: i64) -> Self { let _ = (id, n); Self }
    pub fn view(&self) -> CounterVm { unimplemented!() }
    pub fn handle(&self, _e: CounterEvent) -> CounterVm { unimplemented!() }
}
"#,
    )
    .unwrap();
    let ui = app.join("app-ui/src/lib.rs");
    let src = read(&ui)
        + "\n#[rn::screen(logic = Detail)]\npub fn detail(vm: &CounterVm, ui: &Ui<CounterEvent>) -> View { text(&vm.label) }\n";
    let with = |push: &str| {
        src.replace(
            "note(&vm.details)",
            &format!("button(\"go\").on_press({push})"),
        )
    };

    std::fs::write(&ui, with("ui.push(detail)")).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(err.contains("`detail` takes 2 argument(s) (`Detail::new(id: String, n: i64)`), 0 given; use `ui.push_with(detail, ..)`"), "{err}");

    std::fs::write(&ui, with("ui.push_with(detail, (1, \"x\"))")).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(
        err.contains("argument for `id: String` of `detail` has the wrong kind"),
        "{err}"
    );

    std::fs::write(&ui, with("ui.push_with(missing, 1)")).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(err.contains("`missing` is not a `#[rn::screen]`"), "{err}");

    // A screen with parameters cannot be a root.
    std::fs::write(
        &ui,
        with("ui.push_with(detail, (&vm.label, 3))")
            + "\n#[rn::app]\npub fn app() -> App { stack(detail) }\n",
    )
    .unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(
        err.contains("root screen `detail` cannot take parameters"),
        "{err}"
    );

    std::fs::write(&ui, with("ui.push_with(detail, (&vm.label, 3))")).unwrap();
    let out = rn(&app, &["generate"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let kt = read(
        &app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"),
    );
    assert!(
        kt.contains("nav?.push(RNRoute.Detail(vm.label, 3))"),
        "{kt}"
    );
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/RealNativeRoot.swift"));
    assert!(
        swift.contains("case detail(String, Int64)")
            && swift.contains("case let .detail(id, n): DetailRoute(id: id, n: n)"),
        "{swift}"
    );
}

#[test]
fn list_items_need_a_vec_of_records_with_an_id() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let logic = app.join("app-logic/src/lib.rs");
    std::fs::write(
        &logic,
        read(&logic).replace(
            "pub struct CounterVm {",
            "pub struct Row { pub id: String, pub name: String }\n#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct NoId { pub name: String }\n#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct CounterVm {\n    pub rows: Vec<Row>,\n    pub bad: Vec<NoId>,",
        ),
    )
    .unwrap();
    // `Row` needs its own derive: the replacement put it before CounterVm's.
    let src = read(&logic);
    std::fs::write(
        &logic,
        src.replacen(
            "pub struct Row {",
            "#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct Row {",
            1,
        ),
    )
    .unwrap();
    let ui = app.join("app-ui/src/lib.rs");
    let src = read(&ui);
    std::fs::write(
        &ui,
        src.replace("note(&vm.details)", "list(&vm.bad, |r| text(&r.name))"),
    )
    .unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(err.contains("list rows `NoId` need an `id` field"), "{err}");
    std::fs::write(
        &ui,
        src.replace("note(&vm.details)", "list(&vm.label, |r| text(&r.name))"),
    )
    .unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(
        err.contains("`label` given to `list(..)` must be a `Vec<Row>`"),
        "{err}"
    );
    std::fs::write(
        &ui,
        src.replace("note(&vm.details)", "list(&vm.rows, |r| text(&r.name))"),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(
        swift.contains("ForEach(vm.rows, id: \\.id) { r in") && swift.contains("RNText(r.name"),
        "{swift}"
    );
    let kt = read(
        &app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"),
    );
    assert!(
        kt.contains("itemsIndexed(vm.rows, key = { _, rnKey -> rnKey.id }) { index, r ->"),
        "{kt}"
    );
    // A chat: the list runs from the end.
    std::fs::write(
        &ui,
        src.replace("note(&vm.details)", "list(&vm.rows, |r| text(&r.name)).separator(text(\"-\")).inverted()"),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("inverted: true") && swift.contains(".rnListItem(inverted: true, horizontal: false)"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("inverted = true") && kt.contains("RNListItem(false, true, if (index == 0)"), "{kt}");
    // A grid: cells in columns, the header across them.
    std::fs::write(
        &ui,
        src.replace("note(&vm.details)", "list(&vm.rows, |r| text(&r.name)).columns(2).column_gap(8.0).row_gap(12.0).header(text(\"Top\"))"),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("columns: 2, columnGap: 8, rowGap: 12"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("RNGrid(") && kt.contains("columns = 2") && kt.contains("columnGap = 8f, rowGap = 12f"), "{kt}");
    assert!(kt.contains("item(key = \"rn:header\", span = { androidx.compose.foundation.lazy.grid.GridItemSpan(maxLineSpan) })"), "{kt}");
    assert!(kt.contains("items(vm.rows.size, key = { vm.rows[it].id }) { rnIndex ->") && kt.contains("val r = vm.rows[rnIndex]"), "{kt}");
    // Separators go between rows of cells; an inverted grid starts at the bottom.
    std::fs::write(
        &ui,
        src.replace("note(&vm.details)", "list(&vm.rows, |r| text(&r.name)).columns(3).row_gap(4.0).separator(text(\"-\")).inverted()"),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("inverted: true") && swift.contains("columns: 3, rowGap: 4, gridRows: true"), "{swift}");
    assert!(swift.contains("ForEach(Array(stride(from: 0, to: vm.rows.count, by: 3)), id: \\.self) { rnRow in"), "{swift}");
    assert!(swift.contains("ForEach(vm.rows[rnRow..<min(rnRow + 3, vm.rows.count)], id: \\.id) { r in"), "{swift}");
    assert!(swift.contains(".rnListItem(inverted: true, horizontal: false)"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("RNGrid(") && kt.contains("inverted = true"), "{kt}");
    assert!(kt.contains("for (rnRow in 0 until vm.rows.size step 3) {"), "{kt}");
    assert!(kt.contains("if (rnRow > 0) item(key = \"rn:separator:${vm.rows[rnRow].id}\""), "{kt}");
    assert!(kt.contains("items(minOf(3, vm.rows.size - rnRow), key = { vm.rows[rnRow + it].id }) { rnCell ->"), "{kt}");
    // A grid scrolls vertically; its cells do not move.
    std::fs::write(&ui, src.replace("note(&vm.details)", "list(&vm.rows, |r| text(&r.name)).horizontal().columns(2)")).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(err.contains("`columns` is for a vertical `list(..)`"), "{err}");
}

#[test]
fn input_change_event_must_carry_a_string() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let logic = app.join("app-logic/src/lib.rs");
    let src = read(&logic);
    std::fs::write(
        &logic,
        src.replace(
            "    Increment,",
            "    Increment,\n    Typed(String),\n    Counted(i64),",
        ),
    )
    .unwrap();
    let ui = app.join("app-ui/src/lib.rs");
    let ui_src = read(&ui);
    std::fs::write(
        &ui,
        ui_src.replace(
            "note(&vm.details)",
            "input(&vm.label).on_change(ui.send_with(CounterEvent::Counted))",
        ),
    )
    .unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(err.contains("declare it as `Counted(String)`"), "{err}");
    std::fs::write(
        &ui,
        ui_src.replace(
            "note(&vm.details)",
            "input(&vm.label).on_change(ui.send_with(CounterEvent::Typed))",
        ),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(
        swift.contains("RNInput(vm.label, onChange: { text in send(.typed(text)) })"),
        "{swift}"
    );
    let kt = read(
        &app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"),
    );
    assert!(
        kt.contains("onChange = { text -> send(CounterEvent.Typed(text)) }"),
        "{kt}"
    );
}

#[test]
fn asset_images_are_checked_and_copied_for_both_platforms() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    let src = read(&ui);
    std::fs::write(
        &ui,
        src.replace(
            "note(&vm.details)",
            "asset_image(\"logo\").width(32.0).height(32.0)",
        ),
    )
    .unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(err.contains("no image `assets/images/logo.png`"), "{err}");
    std::fs::create_dir_all(app.join("assets/images")).unwrap();
    std::fs::write(app.join("assets/images/logo.png"), b"\x89PNG fake").unwrap();
    std::fs::write(
        &ui,
        src.replace("note(&vm.details)", "asset_image(\"logo\")"),
    )
    .unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(
        err.contains("an image needs `.width(..)` and `.height(..)`"),
        "{err}"
    );
    std::fs::write(
        &ui,
        src.replace(
            "note(&vm.details)",
            "asset_image(\"logo\").width(32.0).height(32.0)",
        ),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let g = app.join("generated");
    let set = g.join("ios/UI/Sources/RealNativeApp/Resources/Assets.xcassets/logo.imageset");
    assert_eq!(
        std::fs::read(set.join("logo.png")).unwrap(),
        b"\x89PNG fake"
    );
    assert!(read(&set.join("Contents.json")).contains("\"scale\" : \"3x\""));
    assert_eq!(
        std::fs::read(g.join("android/ui/src/main/res/drawable-xxhdpi/logo.png")).unwrap(),
        b"\x89PNG fake"
    );
    // Removing the asset removes the copies.
    std::fs::remove_file(app.join("assets/images/logo.png")).unwrap();
    std::fs::write(&ui, src).unwrap();
    assert!(rn(&app, &["generate"]).status.success());
    assert!(!set.join("logo.png").exists());
}

#[test]
fn phrases_resolve_to_keys_and_locale_files_are_audited() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    // A phrase of the source locale instead of the key.
    std::fs::write(
        &ui,
        read(&ui).replace("tr!(\"counter.reset\")", "tr!(\"Reset\")"),
    )
    .unwrap();
    std::fs::write(
        app.join("locales/de.json"),
        r#"{"counter.increment":"Erhöhen {x}","counter.reset":"Zurücksetzen"}"#,
    )
    .unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(
        err.contains("locales/de.json") && err.contains("missing 1 key(s): counter.details"),
        "{err}"
    );
    assert!(
        err.contains("unknown placeholder in counter.increment: {x}"),
        "{err}"
    );
    std::fs::write(app.join("locales/de.json"), r#"{"counter.increment":"Erhöhen","counter.reset":"Zurücksetzen","counter.details":"Details"}"#).unwrap();
    let out = rn(&app, &["generate"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(
        swift.contains("RNStrings.shared.t(\"counter.reset\")"),
        "{swift}"
    );
    let root = read(
        &app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/RealNativeRoot.kt"),
    );
    assert!(
        root.contains(
            "rnLoconApply(rnLoconStart(RNStrings.deviceLanguages(), RNStrings.savedLanguage))"
        ),
        "{root}"
    );
    // Without `setup!` in app logic the UI cannot get its strings.
    let logic = app.join("app-logic/src/lib.rs");
    std::fs::write(
        &logic,
        read(&logic).replace("realnative_l10n::setup!(source = \"en\");", ""),
    )
    .unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(
        err.contains("add `realnative_l10n::setup!(source = \"en\");`"),
        "{err}"
    );
}

#[test]
fn theme_is_installed_and_tokens_are_inlined() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    // The template keeps its look in app-ui/src/theme/: plain constants per file, styles apart.
    let colors = app.join("app-ui/src/theme/colors.rs");
    std::fs::write(
        &colors,
        "use realnative::prelude::*;\npub const PRIMARY: Color = rgb(0x4F46E5).dark(0x818CF8);\npub const ON_PRIMARY: Color = rgb(0xFFFFFF);\npub const TITLE: Font = font(26.0, 32.0).weight(Weight::Bold);\npub const NOTE_BACKGROUND: Color = rgb(0xF3F4F6).dark(0x1F2937);\npub const NOTE_TEXT: Color = rgb(0x374151);\n",
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let root = read(&app.join("generated/ios/UI/Sources/RealNativeApp/RealNativeRoot.swift"));
    assert!(root.contains("RNTheme.install(colors: [.init(light: 0xF3F4F6, dark: 0x1F2937), .init(light: 0x4F46E5, dark: 0x818CF8)], roles: [\"PRIMARY\": .init(light: 0x4F46E5, dark: 0x818CF8), \"ON_PRIMARY\": .init(light: 0xFFFFFF, dark: 0xFFFFFF)], textStyles: [.title: RNFontSpec(size: 26, lineHeight: 32, weight: 700)])"), "{root}");
    // `.apply(theme::panel)` (theme/styles.rs) is inlined with the token values of theme/metrics.rs.
    let comps = read(&app.join("generated/ios/UI/Sources/RealNativeApp/Components.swift"));
    assert!(comps.contains("background: 0x1000000"), "{comps}");
    let kt = read(
        &app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/RealNativeRoot.kt"),
    );
    assert!(
        kt.contains("RNTheme.install(listOf(0xF3F4F6L to 0x1F2937L, 0x4F46E5L to 0x818CF8L)")
            && kt.contains("RNThemeRoot {"),
        "{kt}"
    );
    // Unknown style, and the same token name defined in a second file.
    let ui = app.join("app-ui/src/lib.rs");
    let src = read(&ui);
    std::fs::write(&ui, src.replace(".apply(theme::panel)", ".apply(theme::nope)")).unwrap();
    std::fs::write(
        app.join("app-ui/src/theme/metrics.rs"),
        read(&app.join("app-ui/src/theme/metrics.rs")) + "pub const NOTE_TEXT: f64 = 1.0;\n",
    )
    .unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(
        err.contains("`nope` is not a `#[rn::style]` function"),
        "{err}"
    );
    assert!(
        err.contains("app-ui/src/theme/metrics.rs:") && err.contains("`NOTE_TEXT` is already defined in app-ui/src/theme/colors.rs:6"),
        "{err}"
    );
}

#[test]
fn deep_links_are_checked_registered_and_opened_by_app_logic_on_both_platforms() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let logic = app.join("app-logic/src/lib.rs");
    std::fs::write(
        &logic,
        read(&logic)
            + r#"
#[derive(uniffi::Object)]
pub struct Detail;
#[uniffi::export]
impl Detail {
    #[uniffi::constructor]
    pub fn new(id: String, n: i64) -> Self { let _ = (id, n); Self }
    pub fn view(&self) -> CounterVm { unimplemented!() }
    pub fn handle(&self, _e: CounterEvent) -> CounterVm { unimplemented!() }
}
"#,
    )
    .unwrap();
    let ui = app.join("app-ui/src/lib.rs");
    let src = read(&ui)
        + "\n#[rn::screen(logic = Detail)]\npub fn detail(vm: &CounterVm, ui: &Ui<CounterEvent>) -> View { text(&vm.label) }\n";
    let with = |links: &str| {
        format!("{src}\n#[rn::app]\npub fn app() -> App {{ stack(counter){links} }}\n")
    };
    let config = app.join("realnative.toml");

    // Links without schemes or hosts.
    std::fs::write(&ui, with(".link(\"items/{id}/{n}\", detail)")).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(err.contains("`.link(..)` needs `[links] schemes"), "{err}");

    std::fs::write(
        &config,
        read(&config) + "\n[links]\nschemes = [\"demo\"]\nhosts = [\"demo.example.com\"]\n",
    )
    .unwrap();
    // Parameters must be the route parameters.
    std::fs::write(&ui, with(".link(\"items/{id}\", detail)")).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(err.contains("link `items/{id}`: its parameters {id} must be the route parameters of `detail`: (id, n)"), "{err}");
    std::fs::write(&ui, with(".link(\"items/{id}/{n}\", missing)")).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(err.contains("`missing` is not a `#[rn::screen]`"), "{err}");

    std::fs::write(
        &ui,
        with(".link(\"items/{id}/{n}\", detail).link(\"\", counter)"),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/RealNativeRoot.swift"));
    assert!(
        swift.contains("if s.count == 3, s[0] == \"items\", let id = Optional(s[1]), let n = Int64(s[2]) { return (0, [RNRoute.detail(id, n)]) }")
            && swift.contains("if s.count == 0 { return (0, []) }")
            && swift.contains(".onOpenURL { url in openLink(url) }")
            // `realnative_logic::open_link(..)` goes the same way.
            && swift.contains("while let link = rnTakeLink() {"),
        "{swift}"
    );
    let plist = read(&app.join("generated/ios/Info.plist"));
    assert!(plist.contains("<string>demo</string>"), "{plist}");
    assert!(
        read(&app.join("generated/ios/RealNative.xcconfig"))
            .contains("INFOPLIST_FILE = $(SRCROOT)/../../generated/ios/Info.plist")
    );
    let manifest = read(&app.join("generated/android/ui/src/main/AndroidManifest.xml"));
    assert!(
        manifest.contains(
            "android:name=\"com.example.demo.MainActivity\" android:launchMode=\"singleTask\""
        ) && manifest.contains("<data android:scheme=\"demo\" />")
            && manifest.contains("<data android:host=\"demo.example.com\" />"),
        "{manifest}"
    );
    let kt = read(
        &app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/RealNativeRoot.kt"),
    );
    assert!(
        kt.contains("val n = s[2].toLongOrNull() ?: return@run")
            && kt.contains("RNLinks.handle(activity?.intent, ::rnLink)")
            && kt.contains("while (true) RNLinks.open(rnTakeLink() ?: break, ::rnLink)"),
        "{kt}"
    );
}

#[test]
fn gate_shows_a_sign_in_stack_until_app_logic_opens_it() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui)
            + "\n#[rn::screen(logic = Counter)]\npub fn sign_in(vm: &CounterVm, ui: &Ui<CounterEvent>) -> View { text(&vm.label) }\n\n#[rn::app]\npub fn app() -> App { stack(counter).gate(app_logic::signed_in, sign_in) }\n",
    )
    .unwrap();
    // Not exported yet: a check error at the call site.
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(
        err.contains("`.gate(..)` needs `#[uniffi::export] pub fn signed_in() -> bool` in app-logic"),
        "{err}"
    );
    let logic = app.join("app-logic/src/lib.rs");
    std::fs::write(
        &logic,
        read(&logic) + "\n#[uniffi::export]\npub fn signed_in() -> bool {\n    true\n}\n",
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/RealNativeRoot.swift"));
    for s in [
        "public private(set) var open = signedIn()",
        "} else if !RNGate.shared.open {\n            RNStack(root: RNRoute.signIn, destination: rnDestination)",
        "RNChanges.shared.bump()\n                RNGate.shared.refresh()",
        "    }\n    RNGate.shared.refresh()\n}",
    ] {
        assert!(swift.contains(s), "{s}\n---\n{swift}");
    }
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/RealNativeRoot.kt"));
    for s in [
        "val v = uniffi.app_logic.signedIn()",
        "    if (!RNGate.open) {\n        RNStack(RNRoute.SignIn) { RNDestination(it) }\n        return\n    }",
        "        RNGate.refresh()\n    }\n}",
        "    }\n    RNGate.refresh()\n}",
    ] {
        assert!(kt.contains(s), "{s}\n---\n{kt}");
    }
}

#[test]
fn ios_and_android_ids_may_differ_and_must_match_the_host_projects() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let toml = app.join("realnative.toml");
    std::fs::write(&toml, read(&toml).replace("[ios]\n", "[ios]\nbundle_id = \"com.example.demo.app\"\n")).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(err.contains("realnative.toml says `com.example.demo.app`"), "{err}");
    let pbx = app.join("native/ios/Demo.xcodeproj/project.pbxproj");
    std::fs::write(&pbx, read(&pbx).replace("PRODUCT_BUNDLE_IDENTIFIER = com.example.demo;", "PRODUCT_BUNDLE_IDENTIFIER = com.example.demo.app;")).unwrap();
    let out = rn(&app, &["check"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    // The URL type of deep links names the iOS id.
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(&ui, read(&ui) + "\n#[rn::app]\npub fn app() -> App { stack(counter).link(\"c\", counter) }\n").unwrap();
    std::fs::write(&toml, read(&toml) + "\n[links]\nschemes = [\"demo\"]\n").unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(read(&app.join("generated/ios/Info.plist")).contains("<string>com.example.demo.app</string>"));
}

#[test]
fn orientation_is_set_on_both_platforms() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    // The default: every orientation, nothing generated for it.
    assert!(rn(&app, &["generate"]).status.success());
    assert!(!app.join("generated/ios/Info.plist").exists());
    let manifest = app.join("generated/android/ui/src/main/AndroidManifest.xml");
    assert!(!read(&manifest).contains("screenOrientation"));

    let toml = app.join("realnative.toml");
    std::fs::write(&toml, read(&toml).replace("[app]\n", "[app]\norientation = \"portrait\"\n")).unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let plist = read(&app.join("generated/ios/Info.plist"));
    assert!(plist.contains("<key>UISupportedInterfaceOrientations</key>\n\t<array>\n\t\t<string>UIInterfaceOrientationPortrait</string>\n\t</array>"), "{plist}");
    assert!(plist.contains("<key>UISupportedInterfaceOrientations~ipad</key>") && plist.contains("<key>UIRequiresFullScreen</key>"), "{plist}");
    assert!(read(&app.join("generated/ios/RealNative.xcconfig")).contains("INFOPLIST_FILE = $(SRCROOT)/../../generated/ios/Info.plist"));
    let m = read(&manifest);
    assert!(m.contains("android:name=\"com.example.demo.MainActivity\" android:screenOrientation=\"portrait\" android:exported=\"true\">"), "{m}");

    std::fs::write(&toml, read(&toml).replace("orientation = \"portrait\"", "orientation = \"sideways\"")).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["generate"]).stderr).to_string();
    assert!(err.contains("orientation"), "{err}");
}

#[test]
fn each_builds_every_row_inside_the_stack() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let logic = app.join("app-logic/src/lib.rs");
    std::fs::write(&logic, read(&logic)
        .replace("pub struct CounterVm {", "pub struct Step {\n    pub id: i64,\n    pub label: String,\n}\n\n#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct CounterVm {\n    pub steps: Vec<Step>,")
        .replace("CounterVm {\n            greeting", "CounterVm {\n            steps: vec![],\n            greeting")).unwrap();
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(&ui, read(&ui).replace("text(&vm.greeting).style(TextStyle::Title).heading(),", "text(&vm.greeting).style(TextStyle::Title).heading(),\n        each(&vm.steps, |s| text(&s.label).max_lines(1)),")).unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("ForEach(vm.steps, id: \\.id) { s in") && swift.contains("RNText(s.label, style: .body, maxLines: 1)") && !swift.contains("RNList("), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("for (s in vm.steps) androidx.compose.runtime.key(s.id) {") && kt.contains("maxLines = 1"), "{kt}");
}

#[test]
fn flex_inside_an_if_branch_grows() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "if details.get() { note(&vm.details) } else { empty() },",
            "if vm.can_reset { vstack![text(\"grown\")].flex(2.0) } else { empty() },",
        ),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    let after = &swift[swift.find("if vm.canReset").expect("the branch")..];
    let branch = &after[..after.find("} else {").unwrap()];
    assert!(branch.contains(".rnGrow(2)") && branch.contains("fillHeight: true"), "{branch}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    let after = &kt[kt.find("if (vm.canReset)").expect("the branch")..];
    let branch = &after[..after.find("} else {").unwrap()];
    assert!(branch.contains("rnGrow(2"), "{branch}");
}

#[test]
fn a_pressable_with_controls_inside_is_a_container() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "if details.get() { note(&vm.details) } else { empty() },",
            "pressable(vstack![text(\"card\"), pressable(text(\"inner\")).on_press(details.toggle())]).on_press(details.toggle()),",
        ),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert_eq!(swift.matches("container: true").count(), 1, "{swift}");
}

#[test]
fn flex_on_scroll_content_fills_the_viewport() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "if details.get() { note(&vm.details) } else { empty() },",
            "scroll(vstack![text(\"top\"), text(\"bottom\")].justify(Justify::SpaceBetween).flex(1.0)).flex(1.0),",
        ),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("fillViewport: true"), "{swift}");
    let after = &swift[swift.find("fillViewport: true").unwrap()..];
    assert!(after.contains("definiteHeight: true"), "{after}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("fillViewport = true"), "{kt}");
}

#[test]
fn a_screen_can_cover_the_tab_bar() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace("    let details = ui.state(false);\n", "    let details = ui.state(false);\n    ui.hide_tab_bar();\n")
            + "\n#[rn::app]\npub fn app() -> App {\n    tabs![tab(counter, \"Counter\"), tab(other, \"Other\")]\n}\n\n#[rn::screen(logic = Counter)]\npub fn other(vm: &CounterVm, ui: &Ui<CounterEvent>) -> View {\n    text(&vm.label)\n}\n",
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains(".rnScreen(title: nil, hidesTabBar: true)"), "{swift}");
    let ui_dir = app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui");
    let kt: String = std::fs::read_dir(&ui_dir).unwrap().flatten().map(|e| read(&e.path())).collect();
    assert!(kt.contains("hidesTabBar = { it is RNRoute.Counter }"), "{kt}");
}

#[test]
fn a_screen_can_turn_the_ios_back_swipe_off() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    let src = read(&ui);
    std::fs::write(&ui, src.replace("    let details = ui.state(false);\n", "    let details = ui.state(false);\n    ui.disable_back_swipe();\n")).unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains(".rnScreen(title: nil, backSwipe: false)"), "{swift}");
    // Twice is an error at the statement.
    std::fs::write(&ui, src.replace("    let details = ui.state(false);\n", "    let details = ui.state(false);\n    ui.disable_back_swipe();\n    ui.disable_back_swipe();\n")).unwrap();
    let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
    assert!(err.contains("expected one `ui.disable_back_swipe();` per screen"), "{err}");
}

#[test]
fn a_screen_can_have_a_background_image() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    let with_bg = read(&ui).replace("    let details = ui.state(false);\n", "    let details = ui.state(false);\n    ui.background_image(\"paper\");\n");
    std::fs::write(&ui, &with_bg).unwrap();
    // Without the asset: reported.
    let out = rn(&app, &["check"]);
    let err = String::from_utf8_lossy(&out.stderr).to_string();
    assert!(!out.status.success() && err.contains("no image `assets/images/paper.png`"), "{err}");
    std::fs::create_dir_all(app.join("assets/images")).unwrap();
    std::fs::write(app.join("assets/images/paper.png"), b"\x89PNG fake").unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("RNRoot(backgroundImage: Image(\"paper\", bundle: .module))"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("RNRoot(backgroundImage = R.drawable.paper)"), "{kt}");
}

#[test]
fn a_box_with_a_minimum_height_justifies_its_children_within_it() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    let src = read(&ui).replace(
        "        text(&vm.greeting).style(TextStyle::Title).heading(),\n",
        "        text(&vm.greeting).style(TextStyle::Title).heading(),\n        vstack![text(\"Go\")].min_height(52.0).padding_v(8.0).justify(Justify::Center),\n",
    );
    std::fs::write(&ui, src).unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    // iOS: the layout is at least 52 − 2 × 8 tall itself (Compose: the heightIn constraint).
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("justify: .center, align: .stretch, wrap: false), definiteWidth: true, minHeight: 36)"), "{swift}");
}

#[test]
fn a_screen_can_put_a_control_in_its_navigation_bar() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "    let details = ui.state(false);\n",
            "    let details = ui.state(false);\n    ui.title(\"Counter\");\n    ui.header_right(pressable(text(\"+\")).on_press(ui.send(CounterEvent::Increment)));\n",
        ),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("ToolbarItem(placement: .topBarTrailing)") && swift.contains("send(.increment)"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("RNScreen(title = \"Counter\", actions = {") && kt.contains("send(CounterEvent.INCREMENT)"), "{kt}");
}

#[test]
fn after_an_event_each_step_of_the_chain_runs_if_its_condition_holds() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "if details.get() { note(&vm.details) } else { empty() },",
            "button(\"Go\").on_press(ui.send(CounterEvent::Increment).then_if(vm.can_reset, ui.pop()).then_if(vm.can_reset, ui.pop_to_root())),",
        ),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("sendThen(.increment) { vm in if vm.canReset { nav?.pop() }; if vm.canReset { nav?.popToRoot() } }"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("if (vm.canReset) { nav?.pop() }; if (vm.canReset) { nav?.popToRoot() }"), "{kt}");
}

#[test]
fn a_screen_no_longer_generated_leaves_an_empty_swift_file() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    let original = read(&ui);
    std::fs::write(&ui, original.clone() + "\n#[rn::screen(logic = Counter)]\npub fn other(vm: &CounterVm, ui: &Ui<CounterEvent>) -> View {\n    text(&vm.label)\n}\n").unwrap();
    assert!(rn(&app, &["generate"]).status.success());
    let other = app.join("generated/ios/UI/Sources/RealNativeApp/OtherScreen.swift");
    assert!(read(&other).contains("struct OtherScreen"));
    // Removed from the app: Xcode still lists the file until its next build, so it stays, empty.
    std::fs::write(&ui, original).unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(read(&other).starts_with("// @generated by realnative — no longer used"), "{}", read(&other));
    assert!(rn(&app, &["generate"]).status.success(), "a later generation accepts the stub");
    // Android has no such listing: its file goes.
    assert!(!app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/OtherScreen.kt").exists());
}

#[test]
fn select_tab_needs_a_tab_root() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "if details.get() { note(&vm.details) } else { empty() },",
            "button(\"Go\").on_press(ui.select_tab(counter)),",
        ),
    )
    .unwrap();
    let out = rn(&app, &["check"]);
    let err = String::from_utf8_lossy(&out.stderr).to_string();
    assert!(!out.status.success() && err.contains("is not the root of a tab"), "{err}");
}

#[test]
fn an_asset_image_can_be_chosen_by_data() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "if details.get() { note(&vm.details) } else { empty() },",
            "asset_image(&vm.label).width(40.0).height(40.0),",
        ),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("RNImage(asset: vm.label, bundle: .module"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("RNImage(rnAsset(vm.label)"), "{kt}");
    let assets = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/Assets.kt"));
    assert!(assets.contains("fun rnAsset(name: String): Int") && assets.contains("else -> 0"), "{assets}");
}

#[test]
fn a_modal_covers_the_screen_while_its_flag_holds() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "if details.get() { note(&vm.details) } else { empty() },",
            "modal(vm.can_reset, vstack![text(\"over\")], ui.send(CounterEvent::Reset)),",
        ),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("RNModal(presented: vm.canReset, onDismiss: { send(.reset) })"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("RNModal(vm.canReset, onDismiss = {"), "{kt}");
}

#[test]
fn a_confirmation_from_a_modal_is_shown_by_the_modal() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "if details.get() { note(&vm.details) } else { empty() },",
            "modal(vm.can_reset, button(\"Drop\").on_press(ui.confirm_destructive(\"Drop?\", \"Gone\", \"Drop\", \"Keep\", ui.send(CounterEvent::Reset))), ui.send(CounterEvent::Reset)),",
        ),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    // On the modal's content, not on the screen (an alert from the screen dismisses the modal).
    let modal = swift.find("RNModal(").unwrap();
    let alert = swift.find(".alert(\"Drop?\"").expect(&swift);
    let screen = swift.find(".rnScreen(").unwrap();
    assert!(modal < alert && alert < screen, "{swift}");
}

#[test]
fn flex_on_a_component_root_is_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(&ui, read(&ui) + "\n#[rn::component]\npub fn wide(t: Str) -> View {\n    text(t).flex(1.0)\n}\n").unwrap();
    let out = rn(&app, &["check"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("on the root of component `wide` has no effect"), "{err}");
}

#[test]
fn a_fragment_is_inlined_into_the_screen() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace("if details.get() { note(&vm.details) } else { empty() },", "shared_part(vm, ui),")
            + "\n#[rn::fragment]\npub fn shared_part(vm: &CounterVm, ui: &Ui<CounterEvent>) -> View {\n    button(\"From the fragment\").on_press(ui.send(CounterEvent::Reset))\n}\n",
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("From the fragment") && swift.contains("send(.reset)"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("From the fragment"), "{kt}");

    // A call of a fragment that does not exist.
    std::fs::write(&ui, read(&ui).replace("shared_part(vm, ui),", "shared_part(vm, ui), missing_part(vm, ui),")).unwrap();
    let out = rn(&app, &["check"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("`missing_part(vm, ui)`: no `#[rn::fragment] fn missing_part`"), "{err}");
}

#[test]
fn a_spinner_shows_activity_in_its_tint() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace("if details.get() { note(&vm.details) } else { empty() },", "spinner().tint(rgb(0x123456)),"),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("RNSpinner(tint: Color(rgb: 0x123456))"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("RNSpinner(rnColor(0x123456), "), "{kt}");
}

#[test]
fn text_lines_can_be_centered() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace("if details.get() { note(&vm.details) } else { empty() },", "text(\"centered\").text_align(TextAlign::Center),"),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("textAlign: .center"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("textAlign = androidx.compose.ui.text.style.TextAlign.Center"), "{kt}");
}

#[test]
fn a_theme_color_can_be_see_through() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "if details.get() { note(&vm.details) } else { empty() },",
            "vstack![].height(4.0).background(BACKDROP),",
        ) + "\npub const BACKDROP: Color = rgba(0x4E3B2C, 0.15).dark_rgba(0x000000, 0.25);\n",
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let root = read(&app.join("generated/ios/UI/Sources/RealNativeApp/RealNativeRoot.swift"));
    // 0.15 × 255 = 38 = 0x26; 0.25 × 255 = 64 = 0x40.
    assert!(root.contains(".init(light: 0x264E3B2C, dark: 0x40000000)"), "{root}");
}

/// An app with a native view `sparkle` declared in app-ui and used on the counter screen.
fn app_with_native_view(dir: &Path, swift: Option<&str>, kotlin: Option<&str>) -> PathBuf {
    let app = new_app(dir);
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "if details.get() { note(&vm.details) } else { empty() },",
            "sparkle(vm.can_reset, 0.5, rgb(0xFFD700), &[rgb(0xFFD700), rgb(0x7EC49D)], text(\"inside\"), ui.send(CounterEvent::Reset)).height(40.0),",
        ) + "\n#[rn::native_view]\npub fn sparkle(active: bool, spread: f64, tint: Color, colors: &[Color], content: View, on_done: Handler) -> View;\n",
    )
    .unwrap();
    if let Some(s) = swift {
        std::fs::create_dir_all(app.join("native/ios/Views")).unwrap();
        std::fs::write(app.join("native/ios/Views/Sparkle.swift"), s).unwrap();
    }
    if let Some(k) = kotlin {
        std::fs::create_dir_all(app.join("native/android/views")).unwrap();
        std::fs::write(app.join("native/android/views/Sparkle.kt"), k).unwrap();
    }
    app
}

const SPARKLE_SWIFT: &str = "import SwiftUI\nstruct SparkleView<Content: View>: View {\n    var body: some View { EmptyView() }\n}\n";
const SPARKLE_KOTLIN: &str = "package com.example.demo.ui\n@androidx.compose.runtime.Composable\nfun SparkleView() {}\n";

#[test]
fn a_native_view_is_called_with_its_arguments_and_compiled_with_the_ui() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app_with_native_view(tmp.path(), Some(SPARKLE_SWIFT), Some(SPARKLE_KOTLIN));
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    for part in [
        "SparkleView(",
        "active: vm.canReset,",
        "spread: 0.5,",
        "tint: Color(rgb: 0xFFD700),",
        "colors: [Color(rgb: 0xFFD700), Color(rgb: 0x7EC49D)],",
        "content: {",
        "RNText(\"inside\"",
        "onDone: { send(.reset) }",
    ] {
        assert!(swift.contains(part), "{part}\n{swift}");
    }
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    for part in [
        "SparkleView(",
        "tint = rnColor(0xFFD700),",
        "colors = listOf(rnColor(0xFFD700), rnColor(0x7EC49D)),",
        "content = {",
        "modifier = ",
    ] {
        assert!(kt.contains(part), "{part}\n{kt}");
    }
    // No generated component for it: the app's files are compiled with the generated UI.
    let comps = std::fs::read_to_string(app.join("generated/ios/UI/Sources/RealNativeApp/Components.swift")).unwrap_or_default();
    assert!(!comps.contains("struct SparkleView"), "{comps}");
    assert_eq!(read(&app.join("generated/ios/UI/Sources/RealNativeApp/NativeViews/Sparkle.swift")), SPARKLE_SWIFT);
    assert_eq!(read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/native/Sparkle.kt")), SPARKLE_KOTLIN);
}

#[test]
fn a_native_view_needs_both_implementations() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app_with_native_view(tmp.path(), Some(SPARKLE_SWIFT), None);
    let out = rn(&app, &["check"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("native view `sparkle` needs a `@Composable fun SparkleView(..)` in `native/android/views/`"), "{err}");
}

#[test]
fn a_native_view_argument_of_the_wrong_kind_is_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let app = app_with_native_view(tmp.path(), Some(SPARKLE_SWIFT), Some(SPARKLE_KOTLIN));
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(&ui, read(&ui).replace("text(\"inside\")", "\"inside\"")).unwrap();
    let out = rn(&app, &["check"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("`sparkle`: `content` takes a view"), "{err}");
}

#[test]
fn an_absolute_fill_child_covers_the_zstack_without_sizing_it() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "if details.get() { note(&vm.details) } else { empty() },",
            "zstack![text(\"in flow\"), vstack![text(\"over\")].absolute_fill()].height(40.0),",
        ),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    let overlay = swift.find(".overlay(alignment: .topLeading)").expect(&swift);
    // After the stack's own box (its height), the covering child inside the overlay.
    assert!(swift[..overlay].rfind(".rnBox(height: 40").is_some() && swift[overlay..].contains("RNText(\"over\""), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("Modifier.matchParentSize()"), "{kt}");
}

#[test]
fn a_confirmation_asked_from_a_row_acts_on_that_row() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let logic = app.join("app-logic/src/lib.rs");
    let src = read(&logic)
        .replace("pub struct CounterVm {", "pub struct Row { pub id: String, pub name: String }\n#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct CounterVm {\n    pub rows: Vec<Row>,")
        .replace("    Increment,", "    Increment,\n    Remove(String),");
    std::fs::write(&logic, src.replacen("pub struct Row {", "#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct Row {", 1)).unwrap();
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "note(&vm.details)",
            "list(&vm.rows, |r| pressable(text(&r.name)).on_press(ui.confirm_destructive(\"Remove?\", \"Gone for good.\", \"Remove\", \"Keep\", ui.send(CounterEvent::Remove(r.id.clone())))))",
        ),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    // The row's action is kept when the dialog is asked; the dialog (outside the row) runs it.
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("confirm0Action = { send(.remove(r.id)) }; confirm0 = true") && swift.contains("{ confirm0Action?() }"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("confirm0Action = { send(CounterEvent.Remove(r.id)) }; confirm0 = true") && kt.contains("onConfirm = { confirm0Action?.invoke() }"), "{kt}");
}

#[test]
fn rows_move_with_on_reorder() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let logic = app.join("app-logic/src/lib.rs");
    let src = read(&logic)
        .replace(
            "pub struct CounterVm {",
            "pub struct Row { pub id: String, pub name: String }\n#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct Move { pub from: i64, pub to: i64 }\n#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct CounterVm {\n    pub rows: Vec<Row>,",
        )
        .replace("    Increment,", "    Increment,\n    Moved(Move),");
    std::fs::write(&logic, src.replacen("pub struct Row {", "#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct Row {", 1)).unwrap();
    let ui = app.join("app-ui/src/lib.rs");
    std::fs::write(
        &ui,
        read(&ui).replace(
            "note(&vm.details)",
            "list(&vm.rows, |r| text(&r.name)).on_reorder(ui.send_with(CounterEvent::Moved))",
        ),
    )
    .unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("onReorder: { m in send(.moved(Move(from: m.from, to: m.to))) }") && swift.contains(".rnReorderRow(rnIndex)"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("onReorder = { m -> send(CounterEvent.Moved(Move(from = m.from, to = m.to))) }") && kt.contains("reorderIndex = index"), "{kt}");
}

/// The modules ship generated bindings: a contract changed without regenerating them (even a doc
/// comment, which is part of the checksums) makes apps stop at launch.
#[test]
fn shipped_module_bindings_match_their_contracts() {
    let framework = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = rn(&framework, &["dev", "module-bindings", "--check"]);
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_scroll_view_hides_the_keyboard_as_asked_and_text_can_be_underlined() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let ui = app.join("app-ui/src/lib.rs");
    let src = read(&ui).replace(
        "        text(&vm.greeting).style(TextStyle::Title).heading(),\n",
        "        text(&vm.greeting).style(TextStyle::Title).heading(),\n        scroll(vstack![text(\"Haus\").underline().strikethrough().markdown().letter_spacing(1.0)]).keyboard_dismiss(KeyboardDismiss::OnDrag),\n        scroll(vstack![text(\"Plain\")]).keyboard_persists_taps(),\n",
    );
    std::fs::write(&ui, src).unwrap();
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    assert!(swift.contains("RNScroll(keyboardDismiss: .onDrag)"), "{swift}");
    assert!(swift.contains("RNScroll(keyboardPersistTaps: true)"), "{swift}");
    // In the initializer's order.
    assert!(swift.contains("letterSpacing: 1, markdown: true, underline: true, strikethrough: true)"), "{swift}");
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    assert!(kt.contains("keyboardDismiss = RNKeyboardDismiss.ON_DRAG"), "{kt}");
    assert!(kt.contains("keyboardPersistTaps = true"), "{kt}");
    assert!(kt.contains("underline = true, strikethrough = true"), "{kt}");
}

#[test]
fn lists_take_scroll_events_viewable_rows_sections_horizontal_grids_and_scroll_methods() {
    let tmp = tempfile::tempdir().unwrap();
    let app = new_app(tmp.path());
    let logic = app.join("app-logic/src/lib.rs");
    let records = "#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct Row { pub id: String, pub name: String, pub at: i64 }\n\
#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct Group { pub id: String, pub title: String, pub items: Vec<Row> }\n\
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]\npub struct Seen { pub first: i64, pub last: i64 }\n\
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]\npub struct Pos { pub y: f64, pub content_height: f64 }\n\
#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct CounterVm {\n    pub rows: Vec<Row>,\n    pub groups: Vec<Group>,\n    pub target: i64,";
    let src = read(&logic)
        .replacen("#[derive(uniffi::Record, Clone, Debug, PartialEq)]\npub struct CounterVm {", records, 1)
        .replacen("    Increment,\n", "    Seen(Seen),\n    Scrolled(Pos),\n    Increment,\n", 1);
    assert!(src.contains("pub struct Group"), "the template's view model moved");
    std::fs::write(&logic, src).unwrap();
    let ui = app.join("app-ui/src/lib.rs");
    let base = read(&ui).replace("    let details = ui.state(false);\n", "    let details = ui.state(false);\n    let r = ui.scroll_ref();\n    let s = ui.scroll_ref();\n");
    let with = |view: &str| {
        std::fs::write(&ui, base.replace("note(&vm.details)", view)).unwrap();
    };
    with(
        "vstack![\
            button(\"Go\").on_press(r.scroll_to_index_at(vm.target, 0.5, true)),\
            button(\"Id\").on_press(r.scroll_to_id(\"7\", false)),\
            button(\"Cat\").on_press(s.scroll_to_section(2, true)),\
            list(&vm.rows, |x| text(&x.name)).header(text(\"Top\")).scroll_ref(&r)\
                .on_viewable_items_changed(ui.send_with(CounterEvent::Seen)).item_visible_percent_threshold(50.0)\
                .on_scroll(ui.send_with(CounterEvent::Scrolled)).scroll_event_throttle(200.0)\
                .initial_scroll_index(3).maintain_visible_content_position().autoscroll_to_top_threshold(40.0),\
            section_list(&vm.groups, |g| &g.items, |g| text(&g.title), |x| text(&x.name)).scroll_ref(&s).sticky_headers(true),\
            list(&vm.rows, |x| text(&x.name)).horizontal().rows(2).row_gap(4.0).separator(text(\"|\")).height(120.0),\
        ]",
    );
    let out = rn(&app, &["generate"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let swift = read(&app.join("generated/ios/UI/Sources/RealNativeApp/CounterScreen.swift"));
    for want in [
        "r.scrollToIndex(Int(vm.target), position: 0.5, animated: true)",
        "r.scrollToId(\"7\", position: 0, animated: false)",
        "s.scrollToSection(2, animated: true)",
        "targets: RNRowTargets(idOfIndex: { i in vm.rows.indices.contains(i) ? vm.rows[i].id : nil }",
        "initialIndex: 3",
        "maintainPosition: true, startKey: vm.rows.first.map { \"\\($0.id)\" }, autoscrollThreshold: 40",
        "viewableThreshold: 50, onViewable: { m in send(.seen(Seen(first: m.first, last: m.last))) }",
        "throttleMs: 200, onScroll: { m in send(.scrolled(Pos(y: m.y, contentHeight: m.contentHeight))) }",
        ".rnViewable(\"\\(x.id)\")",
        "pinnedHeaders: true",
        "Section {",
        ".id(\"rn:section:\\(g.id)\")",
        "horizontal: true",
        "columns: 2, rowGap: 4, gridRows: true",
        "VStack(alignment: .leading, spacing: 4) {",
    ] {
        assert!(swift.contains(want), "missing {want}\n{swift}");
    }
    let kt = read(&app.join("generated/android/ui/src/main/kotlin/com/example/demo/ui/CounterScreen.kt"));
    for want in [
        "r.scrollToIndex(vm.target.toInt(), position = 0.5f, animated = true)",
        "s.scrollToSection(2, animated = true)",
        "lazyIndex = { 1 + it }",
        "indexOfId = { k -> vm.rows.indexOfFirst { it.id.toString() == k } }",
        "initialIndex = 3",
        "startKey = vm.rows.firstOrNull()?.id, autoscrollThreshold = 40f",
        "viewableThreshold = 50f, onViewable = { m -> send(CounterEvent.Seen(Seen(first = m.first, last = m.last))) }",
        "rowOfKey = { k -> vm.rows.indexOfFirst { it.id == k } }",
        "throttleMs = 200, onScroll = { m -> send(CounterEvent.Scrolled(Pos(y = m.y, contentHeight = m.contentHeight))) }",
        "sectionIndex = { k -> 0 + vm.groups.take(k).sumOf { g -> 1 + g.items.size } }",
        "rnSectionHeader(key = \"rn:section:${g.id}\", sticky = true)",
        "itemsIndexed(g.items, key = { _, rnKey -> \"${g.id}/${rnKey.id}\" })",
        "RNGrid(",
        "columns = 2, horizontal = true",
        "RNGridItem(horizontal = true)",
    ] {
        assert!(kt.contains(want), "missing {want}\n{kt}");
    }
    // Methods for the view the handle is attached to; rows of a horizontal grid; sticky headers of sections.
    let cases = [
        ("vstack![button(\"x\").on_press(s.scroll_to_index(1, true)), section_list(&vm.groups, |g| &g.items, |g| text(&g.title), |x| text(&x.name)).scroll_ref(&s)]", "use `scroll_to_section`"),
        ("vstack![button(\"x\").on_press(r.scroll_to_section(1, true)), list(&vm.rows, |x| text(&x.name)).scroll_ref(&r)]", "is for a `section_list(..)`"),
        ("list(&vm.rows, |x| text(&x.name)).rows(2)", "put it after `.horizontal()`"),
        ("list(&vm.rows, |x| text(&x.name)).sticky_headers(false)", "is for `section_list(..)`"),
        ("section_list(&vm.groups, |g| &g.items, |g| text(&g.title), |x| text(&x.name)).on_viewable_items_changed(ui.send_with(CounterEvent::Seen))", "is for `list(..)`"),
        ("section_list(&vm.groups, |g| &g.title, |g| text(&g.title), |x| text(&x.name))", "must be a `Vec<Row>` field of `Group`"),
    ];
    for (view, msg) in cases {
        with(view);
        let err = String::from_utf8_lossy(&rn(&app, &["check"]).stderr).to_string();
        assert!(err.contains(msg), "{view}: expected {msg}\n{err}");
    }
}
