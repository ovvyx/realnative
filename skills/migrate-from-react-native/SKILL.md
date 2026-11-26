---
name: migrate-from-react-native
description: Port a React Native app to RealNative (Rust app logic + generated SwiftUI / Jetpack Compose). Use when asked to migrate, rewrite or port an RN / Expo app, a screen of it, or its native modules to RealNative; covers project setup, mapping RN concepts, the order of work, verification, and the pitfalls found in real migrations.
---

# Migrate a React Native app to RealNative

RealNative apps have no JS runtime: state and logic are Rust (`app-logic`), screens are a Rust UI
subset (`app-ui`) generated into SwiftUI and Compose, platform features are native modules with a
Rust contract. A migration is a rewrite in that shape, screen by screen, with the RN app kept as the
reference until the port reaches parity.

Read the RealNative guide (`docs/guide/` of the framework, agent pages in `docs/guide/agents/`) for
the exact API; this skill is the procedure and the traps.

## 1. Inventory first (read-only)

Before writing code, list from the RN app:
- `package.json` dependencies → for each: what it does, the native SDK behind it (Vision, ML Kit,
  StoreKit 2, Play Billing, AuthenticationServices, Credential Manager, AVSpeechSynthesizer, ...).
  RN wrapper libraries are not reused; their native SDKs are called directly from native modules.
- Navigation tree (auth stack, tabs, modal screens), every screen and its data sources.
- API client: base URL per build type, auth header, global error handling (401 → sign out).
- Storage: MMKV / AsyncStorage keys, SQLite tables, what is secret (tokens).
- Localization files and how strings are looked up (keys or phrases).
- Theme: palette (light/dark), spacing, fonts, icon font.
- Platform ids: iOS `PRODUCT_BUNDLE_IDENTIFIER` and Android `applicationId` — they often differ.
- Existing fixture / screenshot / mock data: it becomes the UI-test data.

Never modify the RN app's branch; work on a branch the user created, in a subfolder (e.g. `rn/`), so
the RN code stays available as the reference.

## 2. Project setup

```
realnative new <dir> --name AppName --bundle-id <android or shared id>
realnative add http; realnative add storage        # prints the app-logic lines for the framework modules
```

- `realnative.toml`: `source_language` = the language the RN code writes its strings in. If the iOS
  and Android ids differ, set `[ios] bundle_id` / `[android] application_id` (keep the store ids:
  Sign in with Apple tokens carry the iOS bundle id as their audience, and the server checks it).
  `realnative check` compares them with the Xcode / Gradle projects.
- Copy the RN locale files into `locales/` unchanged (Locon format: flat key → string, plural
  suffixes `_one/_few/_many/_other`). Phrase lookups (`l('Настройки')`) keep working: `t!("Настройки")` /
  `tr!("Настройки")` resolve the phrase through the source-language file.
- Framework modules (http, storage, notifications, text recognition, photo picker) are dependencies,
  not copies: `realnative add <module>` prints the `app-logic` line. Modules the app needs beyond
  them go to `native_modules/<name>/` (Rust contract crate +
  `ios/` Swift + `android/` Kotlin); UI-scoped contracts (`#[rn::platform(scope = "ui")]`) for
  anything that presents system UI (pickers, sign-in sheets, purchases).

## 3. Mapping

| React Native | RealNative |
|---|---|
| Redux / RTK Query / React Query | `realnative_logic::Query<T>` statics in app logic; `get` in `view()`, `refetch` in async `handle`, `clear()` on sign out |
| `fetch` + base query, Bearer, 401 → logout | `http::Api` in one `api.rs`; map `HttpError::Status{401}` to "end session + `notify_ui()`" |
| MMKV / AsyncStorage | `storage::kv()` (typed serde values) |
| session token in MMKV | `storage::secure_storage()` (Keychain / Keystore) — never kv or SQLite |
| op-sqlite | `storage::open_db(name, MIGRATIONS)` (rusqlite) |
| `isSignedIn ? <Tabs/> : <Auth/>` + `AUTO_LOGOUT` event | `tabs![..].gate(app_logic::signed_in, welcome)`; `notify_ui()` when the session ends outside an event |
| bottom tabs, native stack, modal | `tabs![tab(..).icon("png")]`, `ui.push_with`, `ui.present` / `ui.dismiss` |
| `navigation.navigate` after an async result | `ui.send(Ev::X).then_if(vm.flag, ui.push_with(..))` (`vm` = the returned view model) |
| `Alert.alert` | `ui.alert(cond, ..)` from view-model state, `ui.confirm_destructive(..)` |
| `Linking.openURL` | `ui.open_url(&vm.url)` (build mailto/store URLs in logic) |
| FlatList + RefreshControl + onEndReached | `list(&vm.rows, |r| ..).on_refresh(..).refreshing(vm.x).on_end_reached(..)`; rows need `id` |
| `StyleSheet` + palette hook | `app-ui/src/theme/{colors,metrics,fonts,icons,styles}.rs`; per-screen `<feature>/styles.rs` |
| `colors.light.x` / `colors.dark.x` | `pub const X: Color = rgb(light).dark(dark);` |
| icon font (fontello, vector-icons) | font file in `assets/fonts/<Family>-Regular.ttf`, `Font.family(..)`, glyphs as `pub const NAME: &str = "\u{e801}";` tokens |
| tab bar icons from an icon font | render the glyphs to PNG (3x) into `assets/images/` (tab icons are images) |
| `width: '40%'` progress inside a track | `progress_bar(vm.fraction).background(track).height(h)`; two layers in `zstack!` |
| `react-native-reorderable-list` (`onReorder`, `onLongPress={drag}`) | `list(..).on_reorder(ui.send_with(Ev::Moved))`; reorder the cached data in logic at once, then save |
| BottomSheet in a transparent `Modal` | `modal(vm.menu, zstack![backdrop.absolute_fill(), sheet at the bottom with .offset_when(!vm.sheet_up, ..)], close)`; logic raises `sheet_up` one frame later |
| `StyleSheet.absoluteFill` layers | `.absolute_fill()` in `zstack!` |
| custom effects (particles, Skia drawings, Reanimated gestures) with no DSL equivalent | `#[rn::native_view]` + the app's SwiftUI/Compose code in `native/ios/Views/`, `native/android/views/` (never add app-specific effects to the framework) |
| one big sub-component shared by two screens (`<Feed/>` in Home and Search) | `#[rn::fragment] fn feed(vm, ui)`; a second logic object returning the same VM (wrap the first) |
| `{items.map(i => <Row/>)}` inside a View / ScrollView | `each(&vm.items, |i| ..)` (non-lazy; never `list` inside `scroll`) |
| `numberOfLines`, `textTransform: 'uppercase'`, `letterSpacing` | `.max_lines(n)`, `.uppercase()`, `.letter_spacing(pt)` |
| bottom tabs `tabBarShowLabel: false` | `tabs![..].show_labels(false)` |
| `rem(x)` / scale helpers in styles | compute the numbers once (`floor(16·x)`) into theme / screen style constants, keep the RN expression as a comment |
| `useFocusEffect(refetch)` | nothing: screens re-read `view()` when shown; queries revalidate when stale |
| conditional style `[a, cond && b]` | `if cond { view.apply(a) } else { view.apply(b) }` or `*_when` effects |
| `l('...')` in components | `tr!("...")` in UI; `t!("...")` in logic for formatted text |
| store-screenshot / mock mode | a fixtures backend in `api.rs` behind a debug-only env flag (see §5) |

Visual fidelity: port each screen from its `styles.ts` (sizes, radii, colors, font weights) and
compare with the RN app's screenshots; do not restyle "in the spirit of" the app. Screens without a
navigation header in RN keep their in-content title (no `ui.title`).

Rules of thumb:
- Everything computed (formatting, counts, dates, which alert to show, plural text, URLs) is a
  view-model field. The UI only reads fields, literals, tokens and `tr!`.
- One logic object per screen; shared server data lives in `Query` statics, not in screen objects.
- Keep files small and named by feature on both sides (`app-logic/src/sets.rs`, `app-ui/src/sets/`).

## 4. Order of work

Vertical slices, each built and tested on both platforms before the next:
1. Core: auth gate (language choice / onboarding if the RN app has it), API client + session, all
   tabs with real data in their simplest correct form, profile/settings.
2. The main interaction (lists, gestures, animation, media, ...).
3. Input features (chat, voice, camera, OCR) as native modules.
4. Secondary screens (statistics, rewards).
5. Store integrations: purchases, push, other sign-in providers, crash reporting.

Report honestly per slice: what is done, what is a simplified interim version, what was not run.

## 5. Verification

- `realnative check` → `generate` → `build ios|android`, then the host projects' UI tests.
- UI tests run on fixture data: app logic answers requests from JSON fixtures when a debug-only flag
  is set (`cfg!(debug_assertions) && env var`). iOS: `app.launchEnvironment["X"] = "1"`.
  Android has no launch environment: use a custom `AndroidJUnitRunner` that calls
  `android.system.Os.setenv("X", "1", true)` in `onCreate` (runs before `Application.onCreate`), plus
  the test orchestrator with `clearPackageData` for a clean app per test.
- Reuse the RN app's screenshot fixtures: export them to JSON with a small script (e.g. `bun` running
  the TS fixture module) instead of retyping them.
- Compare screens with the RN app's screenshots (store screenshots are a good reference) side by side;
  record the differences as tasks.
- Measure, do not guess: launch time with `XCTApplicationLaunchMetric`; Android `am start -W`.

## 6. Pitfalls seen in real migrations

| Symptom | Cause | Fix |
|---|---|---|
| Sign in with Apple: server says `jwt audience invalid` | the port changed the iOS bundle id | keep the store id: `[ios] bundle_id` + Xcode `PRODUCT_BUNDLE_IDENTIFIER` (`check` reports a mismatch) |
| Android resource merge fails: `continue is not a valid resource name` | a locale key is a Java keyword | fixed in the generator (`rn_` prefix); update RealNative |
| Swift: `'Progress' is ambiguous` | a logic type named like a Foundation/SwiftUI type | fixed in the generator (module-qualified); update RealNative; prefer distinct names anyway |
| Android crash: intrinsic measurements of SubcomposeLayout | a `list` inside a column | fixed in the runtime; give the list `.flex(1.0)` in a column |
| `generate` refuses: `Localizable.xcstrings` edited by hand | the project was opened in Xcode with an old generator | update RealNative (catalog written in Xcode's format, `manual` entries); `generate --force` once |
| locon audit: two plural forms with the same text | old locon | update locon (forms of one key may share text) |
| text `"\u{e801}"` repeated in screens | icon glyphs inline | `&str` tokens in `theme/icons.rs` |
| 40 constants in `lib.rs` | theme as one inline module | `theme/` folder, one file per kind; screen-only sizes next to the screen |
| tabs never appear after sign-in | gate function not exported / not re-read | `#[uniffi::export] pub fn signed_in() -> bool`; call `notify_ui()` when it changes outside an event |
| a previous user's data flashes after sign-in | query cache survives the session | `Query::clear()` for every query in `end_session` / `start_session` |
| a test cannot find a row button by its title | rows read as "Title, value" | match with `label BEGINSWITH` (iOS) / `onNodeWithText` (Android) |
| Gradle build "succeeds" in a script but nothing ran | invalid `JAVA_HOME` printed as `ERROR:` | check exit codes; use Android Studio's JBR |
| the installed release app vanished from a device | `connectedAndroidTest` runs on every connected device and uninstalls the app under test afterwards (same application id as the release app) | always `ANDROID_SERIAL=<emulator>`; never run instrumentation tests with a personal device plugged in |
| ATD screenshots are black | headless ATD image | use a regular image (Pixel) for visual checks |
| a component cannot take `theme::X` | old RealNative | tokens are component arguments in current versions |
| real API: `invalid type: null, expected a string` (fixtures were fine) | JS treats `null` like a missing field; serde `default` does not | drop `null` object keys before decoding (one helper in `api.rs`), keep `#[serde(default)]` on models; test with a payload full of nulls |
| a UI test's tap on a row does nothing after a part of it became tappable | the innermost `pressable` takes the tap (as `TouchableOpacity` inside `Pressable`) | tap a part that is not its own button in tests; keep only the elements the React Native app made tappable as `pressable` |
| a field shows empty on real data, fine on fixtures | the API sends that field in several shapes (string, list, object of variants) and the JS code handled all of them (`Object.values(..)`) | port every branch of the JS accessor; put each real shape into the fixtures |
| a mutation "fails" and the UI reverts although the server applied it | the endpoint answers 2xx with an empty body | decode as `()`/`Value` (an empty body is `null` in the `http` module) |
| a Swift module `Speech` (or another Apple framework name) breaks `import Speech` elsewhere | SwiftPM product names shadow system frameworks | never name a product like an Apple framework (`Speech`, `Photos`, `Contacts`, …); after renaming, clean DerivedData |
| numbers look different from the React Native app ("1240" vs "1,240") | `toLocaleString` groups digits per language (ICU) | format numbers in app logic per language (some languages keep 4 digits together) |
| `require` maps of images keyed by data | assets are static in both toolchains | `asset_image(&vm.name)` with the name from app logic |
| XCUITest finds buttons of a hidden view (or `accessibility_hidden` content) | XCUITest lists elements VoiceOver skips | check such states by behaviour or by visible text, not by `waitForNonExistence` of a hidden element |
| a row's trailing button sits in the middle | `.flex(1.0)` inside a `#[rn::component]` root does nothing | put `.flex(..)` on the component call (`realnative check` reports it) |
| a modal opened right after another closes never appears (iOS) | UIKit drops a presentation while another dismisses | fixed in the runtime (modals queue); update RealNative |
| sounds keep playing after their view is gone | spoken sequences outlive the view | keep a run counter in app logic, bump it and call `stop()` when the content changes; check it after every `speak` and pause |

When you hit a framework gap, fix it in RealNative (with a test and a guide update) rather than
working around it in the app, and add the trap to this table.
