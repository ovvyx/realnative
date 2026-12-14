//! `realnative check`: validate UI, view-model types and localization keys.
use crate::config::App;
use crate::util::rs_files;
use anyhow::Result;
use realnative_ir::{
    LogicTypes, Screen, component_calls, components_in_file, scan_logic, screens_in_file, tr_keys,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Serialize, Clone)]
pub struct Diagnostic {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "error: {}:{}:{}: {}",
            self.file, self.line, self.column, self.message
        )
    }
}

/// language → key → text
pub type Strings = BTreeMap<String, BTreeMap<String, String>>;

pub struct Analysis {
    /// `#[rn::theme]` tokens and `#[rn::style]` functions.
    pub theme: realnative_ir::Theme,
    /// App logic calls `realnative_l10n::setup!` (the UI reads strings from its table).
    pub locon: bool,
    /// App logic calls `realnative_logic::setup!` (the UI listens for `notify_ui`).
    pub changes: bool,
    pub modules: Vec<crate::modules::Module>,
    /// `#[rn::app]`, or `stack(<app.start_screen>)` without one.
    pub root: realnative_ir::AppRoot,
    /// Deep links declared on the root.
    pub links: Vec<realnative_ir::Link>,
    /// `.gate(check, screen)` on the root: a sign-in / onboarding stack shown instead of the app.
    pub gate: Option<realnative_ir::Gate>,
    pub screens: Vec<Screen>,
    pub components: crate::swift::Components,
    pub types: LogicTypes,
    pub strings: Strings,
    pub diagnostics: Vec<Diagnostic>,
}

fn diag(app: &App, file: &Path, span: proc_macro2::Span, message: impl Into<String>) -> Diagnostic {
    let start = span.start();
    Diagnostic {
        file: file
            .strip_prefix(&app.root)
            .unwrap_or(file)
            .display()
            .to_string(),
        line: start.line,
        column: start.column + 1,
        message: message.into(),
    }
}

pub fn analyze(app: &App) -> Result<Analysis> {
    let mut diagnostics = vec![];
    // `ui.select_tab(screen)` uses, checked against the app's tabs once those are known.
    let mut tab_selects: Vec<(std::path::PathBuf, String)> = vec![];

    let mut types = LogicTypes::default();
    let mut locon_setup = false;
    let mut changes_setup = false;
    let mut logic_phrases: Vec<(String, String)> = vec![];
    for f in rs_files(&app.logic_src())? {
        let src = std::fs::read_to_string(&f)?;
        if src.contains("realnative_l10n::setup!") {
            locon_setup = true;
        }
        if src.contains("realnative_logic::setup!") {
            changes_setup = true;
        }
        match syn::parse_file(&src) {
            Ok(file) => {
                scan_logic(&file, &mut types);
                let rel = f
                    .strip_prefix(&app.root)
                    .unwrap_or(&f)
                    .display()
                    .to_string();
                logic_phrases.extend(
                    crate::l10n::logic_phrases(&file)
                        .into_iter()
                        .map(|p| (p, rel.clone())),
                );
            }
            Err(e) => diagnostics.push(diag(app, &f, e.span(), format!("cannot parse: {e}"))),
        }
    }

    let modules = crate::modules::discover(app, &mut diagnostics)?;
    unused_modules(app, &modules, &mut diagnostics);
    let strings = match locon::load_dir(app.root.join("locales")) {
        Ok(s) => s,
        Err(e) if app.root.join("locales").is_dir() => {
            let file = std::path::Path::new(&e.file)
                .strip_prefix(&app.root)
                .map(|p| p.display().to_string())
                .unwrap_or(e.file);
            diagnostics.push(Diagnostic {
                file,
                line: 1,
                column: 1,
                message: e.message,
            });
            Strings::new()
        }
        Err(_) => Strings::new(),
    };
    crate::l10n::start(&strings, &app.config.app.source_language);
    let source = &app.config.app.source_language;
    if !strings.contains_key(source) {
        diagnostics.push(Diagnostic {
            file: format!("locales/{source}.json"),
            line: 1,
            column: 1,
            message: format!("missing locale file for the source language `{source}`"),
        });
    }

    let mut screens = vec![];
    let mut components = crate::swift::Components::new();
    // Every view tree (screens and components) with its file, to check calls and keys afterwards.
    let mut trees: Vec<(std::path::PathBuf, realnative_ir::Node)> = vec![];
    // `ui.background_image(..)` of each screen: its asset must exist.
    let mut backgrounds: Vec<(std::path::PathBuf, String, proc_macro2::Span)> = vec![];
    let mut root: Option<(std::path::PathBuf, realnative_ir::AppDef)> = None;
    // Theme first (ADR-0014): views resolve tokens and styles from it.
    let mut theme = realnative_ir::Theme::default();
    for f in rs_files(&app.ui_src())? {
        if let Ok(file) = syn::parse_file(&std::fs::read_to_string(&f)?) {
            let label = f.strip_prefix(&app.root).unwrap_or(&f).display().to_string();
            for e in realnative_ir::scan_theme(&file, &label, &mut theme) {
                diagnostics.push(diag(app, &f, e.span(), e.to_string()));
            }
        }
    }
    realnative_ir::set_theme(Some(theme.clone()));
    // Fragments next: screens anywhere in app-ui inline them.
    let mut fragments = std::collections::HashMap::new();
    for f in rs_files(&app.ui_src())? {
        let Ok(file) = syn::parse_file(&std::fs::read_to_string(&f)?) else { continue };
        for (result, span) in realnative_ir::fragments_in_file(&file) {
            match result {
                Ok(fr) => {
                    if fragments.contains_key(&fr.name) {
                        diagnostics.push(diag(app, &f, span, format!("duplicate fragment `{}`", fr.name)));
                    }
                    let mut rows = BTreeMap::new();
                    check_lists(app, &types, &f, &fr.vm_type, &fr.body, &mut rows, &mut diagnostics);
                    trees.push((f.clone(), fr.body.clone()));
                    fragments.insert(fr.name.clone(), fr);
                }
                Err(e) => diagnostics.push(diag(app, &f, e.span(), e.to_string())),
            }
        }
    }
    // Native views of the view crates app-ui depends on (`cards`): declared in their `src/`.
    for vc in crate::generate::view_crates(app) {
        for f in rs_files(&vc.dir.join("src")).unwrap_or_default() {
            let Ok(file) = syn::parse_file(&std::fs::read_to_string(&f)?) else { continue };
            for (result, span) in components_in_file(&file) {
                match result {
                    Ok(c) if c.native => {
                        if components.contains_key(&c.name) {
                            diagnostics.push(diag(app, &f, span, format!("duplicate native view `{}` (also in {})", c.name, vc.name)));
                        }
                        components.insert(c.name.clone(), c);
                    }
                    Ok(_) => {}
                    Err(e) => diagnostics.push(diag(app, &f, e.span(), e.to_string())),
                }
            }
        }
    }
    for f in rs_files(&app.ui_src())? {
        let src = std::fs::read_to_string(&f)?;
        let file = match syn::parse_file(&src) {
            Ok(file) => file,
            Err(e) => {
                diagnostics.push(diag(app, &f, e.span(), format!("cannot parse: {e}")));
                continue;
            }
        };
        let fns: Vec<&syn::ItemFn> = file
            .items
            .iter()
            .filter_map(|i| {
                if let syn::Item::Fn(f) = i {
                    Some(f)
                } else {
                    None
                }
            })
            .filter(|f| {
                f.attrs.iter().any(|a| {
                    a.path()
                        .segments
                        .last()
                        .is_some_and(|s| s.ident == "screen")
                })
            })
            .collect();
        if let Some(r) = realnative_ir::app_in_file(&file) {
            match r {
                Ok(_) if root.is_some() => diagnostics.push(diag(
                    app,
                    &f,
                    proc_macro2::Span::call_site(),
                    "more than one `#[rn::app]` function in app-ui",
                )),
                Ok(r) => root = Some((f.clone(), r)),
                Err(e) => diagnostics.push(diag(app, &f, e.span(), e.to_string())),
            }
        }
        for (result, span) in components_in_file(&file) {
            match result {
                Ok(c) => {
                    if components.contains_key(&c.name) {
                        diagnostics.push(diag(
                            app,
                            &f,
                            span,
                            format!("duplicate component `{}`", c.name),
                        ));
                    }
                    if root_flex(&c.body) {
                        diagnostics.push(diag(
                            app,
                            &f,
                            span,
                            format!(
                                "`.flex(..)` on the root of component `{}` has no effect: the parent stack decides; put it on the call (`{}(..).flex(1.0)`)",
                                c.name, c.name
                            ),
                        ));
                    }
                    trees.push((f.clone(), c.body.clone()));
                    components.insert(c.name.clone(), c);
                }
                Err(e) => diagnostics.push(diag(app, &f, e.span(), e.to_string())),
            }
        }
        for (result, func) in screens_in_file(&file).into_iter().zip(fns) {
            let mut screen = match result {
                Ok(s) => s,
                Err(e) => {
                    diagnostics.push(diag(app, &f, e.span(), e.to_string()));
                    continue;
                }
            };
            let sig = func.sig.ident.span();
            if !types.objects.contains(&screen.logic) {
                diagnostics.push(diag(
                    app,
                    &f,
                    sig,
                    format!(
                        "logic type `{}` is not a `#[derive(uniffi::Object)]` struct in app-logic",
                        screen.logic
                    ),
                ));
            }
            if !types.records.contains(&screen.vm_type) {
                diagnostics.push(diag(app, &f, sig, format!(
                    "view model `{}` must be a `#[derive(uniffi::Record)]` struct declared in app-logic", screen.vm_type)));
            }
            if !types.enums.contains_key(&screen.event_type) {
                diagnostics.push(diag(app, &f, sig, format!(
                    "event type `{}` must be a `#[derive(uniffi::Enum)]` enum declared in app-logic", screen.event_type)));
            }
            if screen.uses_busy() && !types.async_handle.contains(&screen.logic) {
                diagnostics.push(diag(app, &f, sig, format!(
                    "`ui.busy()` is always false: `{}::handle` is not `async`; make it `pub async fn handle(..)` or remove `ui.busy()`",
                    screen.logic
                )));
            }
            for (key, span) in screen.title.iter().flat_map(|t| {
                let mut v = vec![];
                if let realnative_ir::StrExpr::Tr { key, span } = t {
                    v.push((key.clone(), *span));
                }
                v
            }) {
                check_key(app, &strings, &f, &key, span, &mut diagnostics);
            }
            for a in &screen.alerts {
                for t in [&a.title, &a.message, &a.ok] {
                    if let realnative_ir::StrExpr::Tr { key, span } = t {
                        check_key(app, &strings, &f, key, *span, &mut diagnostics);
                    }
                }
            }
            let mut rows = BTreeMap::new();
            check_lists(
                app,
                &types,
                &f,
                &screen.vm_type,
                &screen.body,
                &mut rows,
                &mut diagnostics,
            );
            trees.push((f.clone(), screen.body.clone()));
            if let Some(h) = &screen.header_right {
                trees.push((f.clone(), h.clone()));
            }
            // Fragments were checked on their own; generation sees the whole tree.
            for (span, msg) in realnative_ir::inline_fragments(&mut screen.body, &fragments, &screen.vm_type, &screen.event_type) {
                diagnostics.push(diag(app, &f, span, msg));
            }
            if screens.iter().any(|s: &Screen| s.name == screen.name) {
                diagnostics.push(diag(
                    app,
                    &f,
                    sig,
                    format!("duplicate screen name `{}`", screen.name),
                ));
            }
            if let Some((n, span)) = &screen.background_image {
                backgrounds.push((f.clone(), n.clone(), *span));
            }
            screens.push(screen);
        }
    }
    screens.sort_by(|a, b| a.name.cmp(&b.name));
    for s in &screens {
        let ps = types
            .constructors
            .get(&s.logic)
            .cloned()
            .unwrap_or_default();
        types.screen_params.insert(s.name.clone(), ps);
    }

    for (f, body) in &trees {
        for msg in scroll_ref_methods(body) {
            diagnostics.push(diag(app, f, proc_macro2::Span::call_site(), msg));
        }
        let text_events = input_change_events(body);
        let value_events = native_value_events(body, &components);
        for h in realnative_ir::handlers(body) {
            if let realnative_ir::Handler::SendWith {
                enum_name,
                variant,
                span,
            } = &h
            {
                let payload = types
                    .variants
                    .get(enum_name)
                    .and_then(|v| v.get(variant))
                    .cloned()
                    .flatten();
                let key = (enum_name.clone(), variant.clone());
                if text_events.contains(&key) {
                    if payload.as_deref() != Some("String") {
                        diagnostics.push(diag(app, f, *span, format!(
                            "`{enum_name}::{variant}` gets the text of the field: declare it as `{variant}(String)`"
                        )));
                    }
                } else if let Some((view, t)) = value_events.iter().find(|(k, ..)| *k == key).map(|(_, v, t)| (v, t)) {
                    if payload.as_deref() != Some(t.rust()) {
                        diagnostics.push(diag(app, f, *span, format!(
                            "`{view}` reports a `{0}`: declare `{enum_name}::{variant}({0})`", t.rust()
                        )));
                    }
                } else if let Err(msg) = types.payload_record(enum_name, variant) {
                    diagnostics.push(diag(app, f, *span, msg));
                }
            }
        }
        for (key, span) in tr_keys(body) {
            check_key(app, &strings, f, &key, span, &mut diagnostics);
        }
        for h in realnative_ir::handlers(body) {
            if let realnative_ir::Handler::Push(r) | realnative_ir::Handler::Present(r) = &h {
                check_route(app, &screens, &types, f, r, &mut diagnostics);
            }
            if let realnative_ir::Handler::SelectTab(screen) = &h {
                tab_selects.push((f.to_path_buf(), screen.clone()));
            }
            if let realnative_ir::Handler::Send {
                enum_name,
                variant,
                args,
            } = &h
                && !args.is_empty()
            {
                let payload = types
                    .variants
                    .get(enum_name)
                    .and_then(|v| v.get(variant))
                    .cloned()
                    .flatten();
                match payload.as_deref() {
                    Some(t) if realnative_ir::ROUTE_PARAM_TYPES.contains(&t) => {}
                    _ => diagnostics.push(Diagnostic {
                        file: f.strip_prefix(&app.root).unwrap_or(f).display().to_string(),
                        line: 1,
                        column: 1,
                        message: format!(
                            "`{enum_name}::{variant}` must carry one value of type {} to be sent with an argument",
                            realnative_ir::ROUTE_PARAM_TYPES.join(", ")
                        ),
                    }),
                }
            }
        }
        for (name, args, span) in component_calls(body) {
            let argc = args.len();
            match components.get(&name) {
                None => diagnostics.push(diag(app, f, span, format!(
                    "`{name}` is not a RealNative component; mark the function `#[rn::component]` (or declare `#[rn::native_view]`) in app-ui (built-ins: text, button, pressable, scroll, empty)"
                ))),
                Some(c) if c.params.len() != argc => diagnostics.push(diag(app, f, span, format!(
                    "component `{name}` takes {} argument(s), {argc} given", c.params.len()
                ))),
                Some(c) => {
                    for (p, a) in c.params.iter().zip(&args) {
                        if matches!(a, realnative_ir::Arg::Handler(realnative_ir::Handler::SendWith { .. }))
                            && !matches!(p.kind, realnative_ir::ParamKind::ValueHandler(_))
                        {
                            diagnostics.push(diag(app, f, span, format!(
                                "`{name}`: `{}` runs a handler without a value; use `ui.send(..)` (`ui.send_with(..)` is for views that report one)", p.name
                            )));
                        } else if let Some(want) = arg_mismatch(p.kind, a) {
                            diagnostics.push(diag(app, f, span, format!("`{name}`: `{}` takes {want}", p.name)));
                        }
                    }
                }
            }
        }
    }

    // Native views: the app implements each one on both platforms.
    let (swift_views, kotlin_views) = crate::generate::native_view_sources(app);
    for c in components.values().filter(|c| c.native) {
        let t = crate::swift::component_type(&c.name);
        let checks = [
            ("native/ios/Views", &swift_views, format!("struct {t}"), format!("a SwiftUI `struct {t}: View`")),
            ("native/android/views", &kotlin_views, format!("fun {t}("), format!("a `@Composable fun {t}(..)`")),
        ];
        for (dir, files, needle, what) in checks {
            if !files.iter().any(|(_, text)| text.contains(&needle)) {
                diagnostics.push(Diagnostic {
                    file: dir.to_string(),
                    line: 1,
                    column: 1,
                    message: format!("native view `{}` needs {what} in `{dir}/`", c.name),
                });
            }
        }
    }

    // Fonts: `assets/fonts/<Family>-<Weight>.ttf|otf`; every theme font with a family has its file.
    let (fonts, bad) = crate::generate::app_fonts(app);
    for f in bad {
        diagnostics.push(Diagnostic {
            file: format!("assets/fonts/{f}"),
            line: 1,
            column: 1,
            message: format!(
                "font files are named `<Family>-<Weight>.ttf|otf` with a weight of {}",
                realnative_ir::WEIGHTS
                    .iter()
                    .map(|(n, _)| *n)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        });
    }
    for (name, tok) in &theme.tokens {
        if let realnative_ir::Token::Font(f) = tok
            && let Some(fam) = &f.family
        {
            let faces: Vec<u16> = fonts
                .iter()
                .filter(|x| &x.family == fam)
                .map(|x| x.weight)
                .collect();
            let message = if faces.is_empty() {
                Some(format!(
                    "theme font `{name}`: no files of family `{fam}` in assets/fonts (`{fam}-Regular.ttf`, …)"
                ))
            } else if !faces.contains(&f.weight) {
                let wname = realnative_ir::WEIGHTS
                    .iter()
                    .find(|(_, w)| *w == f.weight)
                    .map_or("?", |(n, _)| n);
                Some(format!(
                    "theme font `{name}`: no `assets/fonts/{fam}-{wname}.ttf|otf` (weights present: {faces:?})"
                ))
            } else {
                None
            };
            if let Some(message) = message {
                let (file, line) = theme.defined.get(name).cloned().unwrap_or_default();
                diagnostics.push(Diagnostic {
                    file,
                    line,
                    column: 1,
                    message,
                });
            }
        }
    }

    // Asset images: the file exists; images have a size, so both platforms agree before the image is
    // loaded.
    let assets = crate::generate::asset_names(app);
    for (f, n, span) in &backgrounds {
        if !assets.contains(n) {
            diagnostics.push(diag(app, f, *span, format!("no image `assets/images/{n}.png`")));
        }
    }
    for n in crate::generate::asset_names(app) {
        if !n
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            diagnostics.push(Diagnostic {
                file: format!("assets/images/{n}.png"),
                line: 1,
                column: 1,
                message:
                    "asset names use lowercase letters, digits and `_` (Android resource rules)"
                        .into(),
            });
        }
    }
    for (f, body) in &trees {
        struct V<'a>(
            &'a [String],
            Vec<(String, proc_macro2::Span)>,
            Vec<proc_macro2::Span>,
            Vec<proc_macro2::Span>,
        );
        impl realnative_ir::Visitor for V<'_> {
            fn node(&mut self, n: &realnative_ir::Node) {
                if let realnative_ir::Node::Progress { span, mods, .. } = n
                    && mods.height.is_none()
                {
                    self.3.push(*span);
                }
                if let realnative_ir::Node::Image { src, mods, .. } = n {
                    if let realnative_ir::ImageSrc::Asset { name, span } = src
                        && !self.0.contains(name)
                    {
                        self.1.push((name.clone(), *span));
                    }
                    // A known box before it loads: a fixed size, or a fixed shape sized by the layout.
                    if (mods.width.is_none() || mods.height.is_none()) && mods.aspect_ratio.is_none() {
                        if let realnative_ir::ImageSrc::Asset { span, .. } = src {
                            self.2.push(*span);
                        } else {
                            self.2.push(proc_macro2::Span::call_site());
                        }
                    }
                }
            }
        }
        let mut v = V(&assets, vec![], vec![], vec![]);
        body.walk(&mut v);
        for (n, span) in v.1 {
            diagnostics.push(diag(
                app,
                f,
                span,
                format!("no image `assets/images/{n}.png`"),
            ));
        }
        for span in v.3 {
            diagnostics.push(diag(app, f, span, "a progress bar needs `.height(..)`"));
        }
        for span in v.2 {
            diagnostics.push(diag(app, f, span, "an image needs `.width(..)` and `.height(..)`, or `.aspect_ratio(..)` (the same box on both platforms before it loads)"));
        }
    }
    let mut links = vec![];
    let mut gate = None;
    let root = match root {
        Some((f, (r, l, g))) => {
            if let Some(g) = &g {
                match types.functions.get(&g.check) {
                    Some((0, ret)) if ret == "bool" => {}
                    _ => diagnostics.push(diag(
                        app,
                        &f,
                        g.span,
                        format!(
                            "`.gate(..)` needs `#[uniffi::export] pub fn {}() -> bool` in app-logic",
                            g.check
                        ),
                    )),
                }
                check_root_screen(app, &screens, &types, &f, &g.screen, g.span, &mut diagnostics);
            }
            gate = g;
            check_links(app, &screens, &types, &r, &f, &l, &mut diagnostics);
            links = l;
            if let realnative_ir::AppRoot::Tabs(tabs) = &r {
                for t in tabs {
                    if !t.show_label && t.icon.is_none() {
                        diagnostics.push(diag(app, &f, t.span, "`.show_labels(false)` needs an `.icon(..)` on every tab"));
                    }
                    if let Some(i) = &t.icon
                        && !assets.contains(i)
                    {
                        diagnostics.push(diag(
                            app,
                            &f,
                            t.span,
                            format!("no image `assets/images/{i}.png` for the tab icon"),
                        ));
                    }
                }
            }
            for (key, span) in r.tr_keys() {
                check_key(app, &strings, &f, &key, span, &mut diagnostics);
            }
            if let realnative_ir::AppRoot::Tabs(tabs) = &r {
                for t in tabs {
                    check_root_screen(
                        app,
                        &screens,
                        &types,
                        &f,
                        &t.screen,
                        t.span,
                        &mut diagnostics,
                    );
                }
            } else if let realnative_ir::AppRoot::Stack(s) = &r {
                check_root_screen(
                    app,
                    &screens,
                    &types,
                    &f,
                    s,
                    proc_macro2::Span::call_site(),
                    &mut diagnostics,
                );
            }
            r
        }
        None => {
            let start = &app.config.app.start_screen;
            if !screens.iter().any(|s| &s.name == start) {
                diagnostics.push(Diagnostic {
                    file: "realnative.toml".into(),
                    line: 1,
                    column: 1,
                    message: format!(
                        "app.start_screen `{start}` is not a `#[rn::screen]` in app-ui"
                    ),
                });
            }
            realnative_ir::AppRoot::Stack(start.clone())
        }
    };
    let tab_roots: Vec<&String> = match &root {
        realnative_ir::AppRoot::Tabs(tabs) => tabs.iter().map(|t| &t.screen).collect(),
        realnative_ir::AppRoot::Stack(_) => vec![],
    };
    for (f, screen) in &tab_selects {
        if !tab_roots.contains(&screen) {
            diagnostics.push(diag(
                app,
                f,
                proc_macro2::Span::call_site(),
                format!("`ui.select_tab({screen})`: `{screen}` is not the root of a tab in `#[rn::app]`"),
            ));
        }
    }
    // Locale files audit (Locon rules) against UI and app-logic phrases.
    let mut used = crate::l10n::used();
    if !used.is_empty() && !locon_setup {
        diagnostics.push(Diagnostic {
            file: "app-logic".into(),
            line: 1,
            column: 1,
            message: format!(
                "the UI uses `tr!`: add `realnative_l10n::setup!(source = \"{}\");` to app-logic (dependencies `realnative-l10n`, `locon`, `include_dir`)",
                app.config.app.source_language
            ),
        });
    }
    used.extend(logic_phrases);
    if !strings.is_empty() {
        for i in locon::check(&strings, &app.config.app.source_language, &used) {
            diagnostics.push(Diagnostic {
                file: i.file,
                line: 1,
                column: 1,
                message: i.message,
            });
        }
    }
    check_app_ids(app, &mut diagnostics);
    check_entitlements(app, &modules, &mut diagnostics);
    realnative_ir::set_theme(None);
    Ok(Analysis {
        theme,
        locon: locon_setup,
        changes: changes_setup,
        modules,
        root,
        links,
        gate,
        screens,
        components,
        types,
        strings,
        diagnostics,
    })
}

/// A `tr!(..)` string: a key or a phrase of the source locale (Locon). Resolved keys are remembered
/// for the generators ([`crate::l10n`]); everything used is audited with the locale files.
fn check_key(
    app: &App,
    _strings: &Strings,
    f: &Path,
    key: &str,
    span: proc_macro2::Span,
    out: &mut Vec<Diagnostic>,
) {
    let rel = f.strip_prefix(&app.root).unwrap_or(f).display().to_string();
    crate::l10n::use_phrase(key, &rel);
    if crate::l10n::resolve(key).is_none() {
        out.push(diag(
            app,
            f,
            span,
            format!(
                "`{key}` is neither a key nor a phrase of locales/{}.json",
                app.config.app.source_language
            ),
        ));
    }
}

/// The record type at `path` (`["sets"]` from the view model, `["@set", "cards"]` from a row).
fn field_type(
    types: &LogicTypes,
    vm_type: &str,
    rows: &BTreeMap<String, String>,
    path: &[String],
) -> Option<String> {
    let (mut ty, rest) = match path.split_first()? {
        (r, rest) if r.starts_with('@') => (rows.get(&r[1..])?.clone(), rest),
        _ => (vm_type.to_string(), path),
    };
    for seg in rest {
        let fields = types.record_fields.get(&ty)?;
        ty = fields.iter().find(|(n, _)| n == seg)?.1.clone();
    }
    Some(ty)
}

/// `list(&vm.items, |row| ..)`: `items` is a `Vec` of a record with an `id` field.
fn check_lists(
    app: &App,
    types: &LogicTypes,
    f: &Path,
    vm_type: &str,
    n: &realnative_ir::Node,
    rows: &mut BTreeMap<String, String>,
    out: &mut Vec<Diagnostic>,
) {
    use realnative_ir::Node;
    match n {
        Node::Flex { children, .. } | Node::Overlay { children, .. } => children
            .iter()
            .for_each(|c| check_lists(app, types, f, vm_type, c, rows, out)),
        Node::Pressable { child, .. } | Node::Scroll { child, .. } => {
            check_lists(app, types, f, vm_type, child, rows, out)
        }
        Node::If {
            then, otherwise, ..
        } => {
            check_lists(app, types, f, vm_type, then, rows, out);
            check_lists(app, types, f, vm_type, otherwise, rows, out);
        }
        // Views passed to native views.
        Node::Component { args, .. } => {
            for a in args {
                if let realnative_ir::Arg::View(n) = a {
                    check_lists(app, types, f, vm_type, n, rows, out);
                }
            }
        }
        Node::List {
            items,
            row,
            body,
            props,
            ..
        } => {
            let file = f.strip_prefix(&app.root).unwrap_or(f).display().to_string();
            let shown = items.join(".").replace('@', "");
            let elem = field_type(types, vm_type, rows, items).and_then(|t| {
                t.strip_prefix("Vec<")
                    .and_then(|x| x.strip_suffix('>'))
                    .map(str::to_string)
            });
            match &elem {
                None => out.push(Diagnostic { file: file.clone(), line: 1, column: 1, message: format!(
                    "`{shown}` given to `list(..)` must be a `Vec<Row>` field of a `#[derive(uniffi::Record)]`"
                )}),
                Some(t) => {
                    let has_id = types.record_fields.get(t).is_some_and(|fs| fs.iter().any(|(n, _)| n == "id"));
                    if !has_id {
                        out.push(Diagnostic { file: file.clone(), line: 1, column: 1, message: format!(
                            "list rows `{t}` need an `id` field (the row key): a `#[derive(uniffi::Record)]` with `pub id: String` or an integer"
                        )});
                    }
                }
            }
            for p in [&props.header, &props.footer, &props.empty]
                .into_iter()
                .flatten()
            {
                check_lists(app, types, f, vm_type, p, rows, out);
            }
            // `section_list`: the sections are the items; each has its own rows.
            let mut section_var = None;
            let elem = match (&props.sections, elem) {
                (Some(sec), Some(st)) => {
                    rows.insert(sec.var.clone(), st.clone());
                    section_var = Some(sec.var.clone());
                    check_lists(app, types, f, vm_type, &sec.header, rows, out);
                    let shown = sec.rows[1..].join(".");
                    let rt = field_type(types, vm_type, rows, &sec.rows).and_then(|t| {
                        t.strip_prefix("Vec<").and_then(|x| x.strip_suffix('>')).map(str::to_string)
                    });
                    match &rt {
                        None => out.push(Diagnostic { file: file.clone(), line: 1, column: 1, message: format!(
                            "the rows of a section (`{}.{shown}`) must be a `Vec<Row>` field of `{st}`", sec.var
                        )}),
                        Some(t) if !types.record_fields.get(t).is_some_and(|fs| fs.iter().any(|(n, _)| n == "id")) => {
                            out.push(Diagnostic { file: file.clone(), line: 1, column: 1, message: format!(
                                "section rows `{t}` need an `id` field (the row key): a `#[derive(uniffi::Record)]` with `pub id: String` or an integer"
                            )});
                        }
                        Some(_) => {}
                    }
                    rt
                }
                (_, e) => e,
            };
            if let Some(t) = elem {
                rows.insert(row.clone(), t);
            }
            if let Some(s) = &props.separator {
                check_lists(app, types, f, vm_type, s, rows, out);
            }
            check_lists(app, types, f, vm_type, body, rows, out);
            rows.remove(row);
            if let Some(v) = section_var {
                rows.remove(&v);
            }
        }
        _ => {}
    }
}

/// Scroll methods called on a handle whose view lacks them: rows (`scroll_to_index`, `scroll_to_id`)
/// are for a `list(..)`, sections (`scroll_to_section`) for a `section_list(..)`.
fn scroll_ref_methods(body: &realnative_ir::Node) -> Vec<String> {
    use realnative_ir::{Handler, Node, ScrollAction};
    use std::collections::BTreeMap;
    /// Handle → "scroll", "list" or "sections".
    struct Kinds(BTreeMap<String, &'static str>);
    impl realnative_ir::Visitor for Kinds {
        fn node(&mut self, n: &Node) {
            match n {
                Node::Scroll { props, .. } => {
                    if let Some(r) = &props.scroll_ref {
                        self.0.insert(r.clone(), "scroll");
                    }
                }
                Node::List { props, .. } => {
                    if let Some(r) = &props.scroll.scroll_ref {
                        self.0.insert(r.clone(), if props.sections.is_some() { "sections" } else { "list" });
                    }
                }
                _ => {}
            }
        }
    }
    let mut k = Kinds(BTreeMap::new());
    body.walk(&mut k);
    let mut out = vec![];
    for h in realnative_ir::handlers(body) {
        let Handler::Scroll { target, action } = &h else { continue };
        let kind = k.0.get(target).copied();
        let (method, wants) = match action {
            ScrollAction::ToIndex { .. } => ("scroll_to_index", "list"),
            ScrollAction::ToId { .. } => ("scroll_to_id", "list"),
            ScrollAction::ToSection { .. } => ("scroll_to_section", "sections"),
            _ => continue,
        };
        match kind {
            Some(kd) if kd == wants => {}
            Some(_) if wants == "list" => out.push(format!(
                "`{target}.{method}(..)` scrolls to a row of a `list(..)`; `{target}` is attached to a {}",
                if kind == Some("sections") { "`section_list(..)` (use `scroll_to_section`)" } else { "`scroll(..)` (use `scroll_to`)" }
            )),
            Some(_) => out.push(format!(
                "`{target}.scroll_to_section(..)` is for a `section_list(..)`; `{target}` is attached to another view"
            )),
            None => out.push(format!("`{target}` is not attached to a view: add `.scroll_ref(&{target})` to a `list(..)`")),
        }
    }
    out
}

/// `(enum, variant)` of every `input(..).on_change(ui.send_with(E::V))`.
fn input_change_events(body: &realnative_ir::Node) -> Vec<(String, String)> {
    struct V(Vec<(String, String)>);
    impl realnative_ir::Visitor for V {
        fn node(&mut self, n: &realnative_ir::Node) {
            if let realnative_ir::Node::Input { props, .. } = n
                && let Some(realnative_ir::Handler::SendWith {
                    enum_name, variant, ..
                }) = &props.on_change
            {
                self.0.push((enum_name.clone(), variant.clone()));
            }
        }
    }
    let mut v = V(vec![]);
    body.walk(&mut v);
    v.0
}

/// `(enum, variant)` of every `ui.send_with(E::V)` given to a native view's value handler, with the
/// view and the type it reports.
fn native_value_events(
    body: &realnative_ir::Node,
    components: &crate::swift::Components,
) -> Vec<((String, String), String, realnative_ir::ValueType)> {
    let mut out = vec![];
    for (name, args, _) in component_calls(body) {
        let Some(c) = components.get(&name).filter(|c| c.native) else { continue };
        for (p, a) in c.params.iter().zip(&args) {
            if let (
                realnative_ir::ParamKind::ValueHandler(t),
                realnative_ir::Arg::Handler(realnative_ir::Handler::SendWith { enum_name, variant, .. }),
            ) = (p.kind, a)
            {
                out.push(((enum_name.clone(), variant.clone()), name.clone(), t));
            }
        }
    }
    out
}

fn find_screen<'a>(screens: &'a [Screen], name: &str) -> Option<&'a Screen> {
    screens.iter().find(|s| s.name == name)
}

/// A root screen exists and its logic takes no constructor parameters.
fn check_root_screen(
    app: &App,
    screens: &[Screen],
    types: &LogicTypes,
    f: &Path,
    name: &str,
    span: proc_macro2::Span,
    out: &mut Vec<Diagnostic>,
) {
    match find_screen(screens, name) {
        None => out.push(diag(
            app,
            f,
            span,
            format!("`{name}` is not a `#[rn::screen]` in app-ui"),
        )),
        Some(s) => {
            let params = types.constructors.get(&s.logic).map_or(0, Vec::len);
            if params > 0 {
                out.push(diag(
                    app,
                    f,
                    span,
                    format!(
                        "root screen `{name}` cannot take parameters: `{}::new` has {params}",
                        s.logic
                    ),
                ));
            }
        }
    }
}

/// `ui.push_with(screen, args)`: the screen exists; args match its logic constructor.
fn check_route(
    app: &App,
    screens: &[Screen],
    types: &LogicTypes,
    f: &Path,
    r: &realnative_ir::Route,
    out: &mut Vec<Diagnostic>,
) {
    use realnative_ir::{Arg, BoolExpr, StrExpr};
    let Some(s) = find_screen(screens, &r.screen) else {
        out.push(diag(
            app,
            f,
            r.span,
            format!("`{}` is not a `#[rn::screen]` in app-ui", r.screen),
        ));
        return;
    };
    let empty = vec![];
    let params = types.constructors.get(&s.logic).unwrap_or(&empty);
    if params.len() != r.args.len() {
        let sig: Vec<String> = params.iter().map(|(n, t)| format!("{n}: {t}")).collect();
        out.push(diag(
            app,
            f,
            r.span,
            format!(
                "`{}` takes {} argument(s) (`{}::new({})`), {} given{}",
                r.screen,
                params.len(),
                s.logic,
                sig.join(", "),
                r.args.len(),
                if r.args.is_empty() && !params.is_empty() {
                    format!("; use `ui.push_with({}, ..)`", r.screen)
                } else {
                    String::new()
                }
            ),
        ));
        return;
    }
    for ((name, ty), a) in params.iter().zip(&r.args) {
        if !realnative_ir::ROUTE_PARAM_TYPES.contains(&ty.as_str()) {
            out.push(diag(
                app,
                f,
                r.span,
                format!(
                    "`{}::new` parameter `{name}: {ty}` cannot be a route parameter; use one of {}",
                    s.logic,
                    realnative_ir::ROUTE_PARAM_TYPES.join(", ")
                ),
            ));
            continue;
        }
        let ok = match a {
            Arg::Str(StrExpr::Literal(_)) => ty == "String",
            Arg::Str(_) => false,
            Arg::Num(_) => ty != "String" && ty != "bool",
            Arg::Bool(BoolExpr::Literal(_)) => ty == "bool",
            _ => true, // view-model fields: the Swift/Kotlin compiler checks the type
        };
        if !ok {
            out.push(diag(
                app,
                f,
                r.span,
                format!(
                    "argument for `{name}: {ty}` of `{}` has the wrong kind",
                    r.screen
                ),
            ));
        }
    }
}

/// Route parameter types a link segment can be converted to.
const LINK_TYPES: [&str; 8] = ["String", "bool", "i32", "i64", "u32", "u64", "f32", "f64"];

fn check_links(
    app: &App,
    screens: &[Screen],
    types: &LogicTypes,
    root: &realnative_ir::AppRoot,
    f: &Path,
    links: &[realnative_ir::Link],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !links.is_empty() && app.config.links.schemes.is_empty() && app.config.links.hosts.is_empty()
    {
        diagnostics.push(Diagnostic {
            file: "realnative.toml".into(),
            line: 1,
            column: 1,
            message: "`.link(..)` needs `[links] schemes = [\"myapp\"]` and/or `hosts = [\"example.com\"]`".into(),
        });
    }
    for s in &app.config.links.schemes {
        let ok = s.chars().next().is_some_and(|c| c.is_ascii_lowercase())
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c));
        if !ok || ["http", "https"].contains(&s.as_str()) {
            diagnostics.push(Diagnostic {
                file: "realnative.toml".into(),
                line: 1,
                column: 1,
                message: format!("links.schemes: `{s}` is not a custom URL scheme (lowercase letters, digits, + - .)"),
            });
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for l in links {
        let Some(screen) = screens.iter().find(|s| s.name == l.screen) else {
            diagnostics.push(diag(
                app,
                f,
                l.span,
                format!("`{}` is not a `#[rn::screen]`", l.screen),
            ));
            continue;
        };
        if !seen.insert(
            l.segments
                .clone()
                .into_iter()
                .map(|s| match s {
                    realnative_ir::LinkSeg::Lit(x) => x,
                    realnative_ir::LinkSeg::Param(_) => "{}".into(),
                })
                .collect::<Vec<_>>(),
        ) {
            diagnostics.push(diag(
                app,
                f,
                l.span,
                format!("link `{}` repeats an earlier pattern", l.pattern),
            ));
        }
        let ctor = types
            .constructors
            .get(&screen.logic)
            .cloned()
            .unwrap_or_default();
        let path: Vec<&str> = l.params();
        let names: Vec<&str> = ctor.iter().map(|(n, _)| n.as_str()).collect();
        let mut sorted_path = path.clone();
        sorted_path.sort();
        let mut sorted_names = names.clone();
        sorted_names.sort();
        if sorted_path != sorted_names {
            diagnostics.push(diag(
                app,
                f,
                l.span,
                format!(
                    "link `{}`: its parameters {{{}}} must be the route parameters of `{}`: ({})",
                    l.pattern,
                    path.join("}, {"),
                    l.screen,
                    names.join(", ")
                ),
            ));
        }
        for (n, t) in &ctor {
            if !LINK_TYPES.contains(&t.as_str()) {
                diagnostics.push(diag(app, f, l.span, format!("link `{}`: parameter `{n}: {t}` cannot come from a URL (String, bool, integers, f32, f64)", l.pattern)));
            }
        }
        let _ = root;
    }
}

/// The ids the host projects build must be the ones `realnative.toml` declares (tools launch the
/// app by it; Sign in with Apple tokens carry the iOS bundle id as their audience).
fn check_app_ids(app: &App, out: &mut Vec<Diagnostic>) {
    let ids = |path: &Path, key: &str| -> Option<Vec<String>> {
        let text = std::fs::read_to_string(path).ok()?;
        Some(
            text.lines()
                .filter_map(|l| {
                    let rest = l.trim().strip_prefix(key)?.trim_start().strip_prefix('=')?;
                    let v = rest.trim().trim_end_matches(';').trim().trim_matches('"');
                    (!v.is_empty() && !v.contains("$(")).then(|| v.to_string())
                })
                .collect(),
        )
    };
    let pbx = crate::native::ios_project(&app.root).map(|n| format!("native/ios/{n}.xcodeproj/project.pbxproj"));
    if let Ok(pbx) = &pbx
        && let Some(found) = ids(&app.root.join(pbx), "PRODUCT_BUNDLE_IDENTIFIER")
    {
        let want = app.config.ios_bundle_id();
        if !found.is_empty() && !found.iter().any(|f| f == want) {
            out.push(Diagnostic {
                file: pbx.clone(),
                line: 1,
                column: 1,
                message: format!(
                    "the Xcode project builds {found:?}, realnative.toml says `{want}`: set PRODUCT_BUNDLE_IDENTIFIER, or `[ios] bundle_id` when the iOS id differs from app.bundle_id"
                ),
            });
        }
    }
    let android = app.root.join("native/android/app/build.gradle.kts");
    if let Some(found) = ids(&android, "applicationId") {
        let want = app.config.android_application_id();
        if !found.is_empty() && !found.iter().any(|f| f == want) {
            out.push(Diagnostic {
                file: "native/android/app/build.gradle.kts".into(),
                line: 1,
                column: 1,
                message: format!(
                    "the Android app builds {found:?}, realnative.toml says `{want}`: set applicationId, or `[android] application_id` when it differs from app.bundle_id"
                ),
            });
        }
    }
}

/// Each entitlement a module needs (`ios_entitlements`) must be in the app's `.entitlements` file
/// (`CODE_SIGN_ENTITLEMENTS` of the Xcode project): the build signs fine without it, and only at run
/// time does iOS refuse, e.g. no push token, so no pushes.
fn check_entitlements(app: &App, modules: &[crate::modules::Module], out: &mut Vec<Diagnostic>) {
    let ios = app.root.join("native/ios");
    let Ok(project) = crate::native::ios_project(&app.root) else { return };
    let pbx_path = format!("native/ios/{project}.xcodeproj/project.pbxproj");
    let Ok(pbx) = std::fs::read_to_string(app.root.join(&pbx_path)) else { return };
    let mut needed: Vec<(&str, &str)> = modules
        .iter()
        .filter(|m| m.ios)
        .flat_map(|m| m.ios_entitlements.iter().map(move |k| (k.as_str(), m.name.as_str())))
        .collect();
    needed.sort();
    needed.dedup_by(|a, b| a.0 == b.0);
    if needed.is_empty() {
        return;
    }
    let files: std::collections::BTreeSet<String> = pbx
        .lines()
        .filter_map(|l| {
            let v = l.trim().strip_prefix("CODE_SIGN_ENTITLEMENTS")?.trim_start().strip_prefix('=')?;
            Some(v.trim().trim_end_matches(';').trim().trim_matches('"').to_string())
        })
        .filter(|v| !v.is_empty())
        .collect();
    let example = |k: &str| match k {
        "aps-environment" => "`<key>aps-environment</key><string>development</string>` (an App Store export makes it `production`)".to_string(),
        "com.apple.developer.applesignin" => "`<key>com.apple.developer.applesignin</key><array><string>Default</string></array>` (the Sign in with Apple capability)".to_string(),
        _ => format!("`<key>{k}</key>`"),
    };
    if files.is_empty() {
        for (k, m) in needed {
            out.push(d_at(
                &pbx_path,
                format!("module `{m}` needs the iOS entitlement `{k}`: add an `.entitlements` file to the app target (CODE_SIGN_ENTITLEMENTS) with {}", example(k)),
            ));
        }
        return;
    }
    for f in files {
        let rel = f.replace("$(SRCROOT)/", "");
        let text = std::fs::read_to_string(ios.join(&rel)).unwrap_or_default();
        for (k, m) in &needed {
            if !text.contains(&format!("<key>{k}</key>")) {
                out.push(d_at(
                    &format!("native/ios/{rel}"),
                    format!("module `{m}` needs the iOS entitlement `{k}`, missing here: add {}", example(k)),
                ));
            }
        }
    }
}

fn d_at(file: &str, message: String) -> Diagnostic {
    Diagnostic { file: file.into(), line: 1, column: 1, message }
}

/// Whether a component's root view (any branch of a root `if`) has `.flex(..)`.
fn root_flex(n: &realnative_ir::Node) -> bool {
    match n {
        realnative_ir::Node::If { then, otherwise, .. } => root_flex(then) || root_flex(otherwise),
        _ => n.mods().is_some_and(|m| m.flex.is_some()),
    }
}

/// What a parameter takes when `a` does not fit it (colors and views only go to native views).
fn arg_mismatch(kind: realnative_ir::ParamKind, a: &realnative_ir::Arg) -> Option<&'static str> {
    use realnative_ir::{Arg, ParamKind as K};
    let view = matches!(a, Arg::View(_));
    let colors = matches!(a, Arg::Colors(_));
    let color = matches!(a, Arg::Color(_));
    let handler = matches!(a, Arg::Handler(_) | Arg::Param(_));
    let field = matches!(a, Arg::Field(_) | Arg::Param(_));
    match kind {
        K::ValueHandler(_) if !handler => Some("a handler (`ui.send_with(Ev::Changed)` or `ui.send(..)`)"),
        K::Strs if !field => Some("a list of texts from the view model (`&vm.options`)"),
        K::View if !view => Some("a view (`vstack![..]`, `text(..)`, a component call)"),
        K::Colors if !colors => Some("a list of colors (`&[theme::A, theme::B]`)"),
        K::Color if !color => Some("a color (`theme::X` or `rgb(..)`)"),
        K::Str | K::Bool | K::Num | K::Handler if view || colors || color => {
            Some("text, a number, a flag or a handler, not a view or a color")
        }
        _ => None,
    }
}

/// A module crate app logic never names is left out of the logic library by Rust, while the
/// generated UI calls into it: the iOS build would fail at link time with unknown `ffi_<module>_*`
/// symbols. Said here instead.
fn unused_modules(app: &App, modules: &[crate::modules::Module], diagnostics: &mut Vec<Diagnostic>) {
    let mut sources = String::new();
    let mut stack = vec![app.root.join("app-logic/src")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                sources.push_str(&std::fs::read_to_string(&p).unwrap_or_default());
            }
        }
    }
    for m in modules {
        let Some(lib) = &m.lib_name else { continue };
        let used = sources.contains(&format!("{lib}::"))
            || sources.contains(&format!("use {lib}"))
            || sources.contains(&format!("extern crate {lib}"));
        if !used {
            diagnostics.push(Diagnostic {
                file: "app-logic/Cargo.toml".into(),
                line: 1,
                column: 1,
                message: format!(
                    "module `{}` is a dependency of app-logic but app logic never uses it (Rust leaves it out and the app fails to link): call it, add `pub use {lib};` to app-logic/src/lib.rs, or remove the dependency",
                    m.name
                ),
            });
        }
    }
}
