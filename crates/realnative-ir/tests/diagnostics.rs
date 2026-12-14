use realnative_ir::*;

fn screens(src: &str) -> Vec<syn::Result<Screen>> {
    screens_in_file(&syn::parse_file(src).unwrap())
}

const OK: &str = r#"
#[rn::screen(logic = Counter)]
pub fn counter(vm: &CounterVm, ui: &Ui<CounterEvent>) -> View {
    let details = ui.state(false);
    vstack![
        text(&vm.label),
        button(tr!("counter.increment")).on_press(ui.send(CounterEvent::Increment)),
        button(tr!("counter.reset")).enabled(vm.can_reset).on_press(ui.send(CounterEvent::Reset)),
        button(tr!("counter.details")).on_press(details.toggle()),
        if details.get() { text(&vm.details) } else { empty() },
        zstack![text("a"), text("b")],
    ]
    .spacing(16.0)
}
"#;

#[test]
fn parses_valid_screen() {
    let s = screens(OK).pop().unwrap().unwrap();
    assert_eq!(
        (
            s.name.as_str(),
            s.logic.as_str(),
            s.vm_type.as_str(),
            s.event_type.as_str()
        ),
        ("counter", "Counter", "CounterVm", "CounterEvent")
    );
    let keys: Vec<_> = s.tr_keys().into_iter().map(|(k, _)| k).collect();
    assert_eq!(
        keys,
        ["counter.increment", "counter.reset", "counter.details"]
    );
}

fn first_error(body: &str) -> String {
    let src =
        format!("#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View {{ {body} }}");
    screens(&src)
        .pop()
        .unwrap()
        .expect_err("expected an error")
        .to_string()
}

#[test]
fn rejects_logic_in_ui() {
    assert!(
        first_error(r#"text(format!("{}", vm.x))"#)
            .contains("move this computation into app-logic")
    );
    assert!(
        first_error("if vm.label.len() > 3 { empty() } else { empty() }")
            .contains("move this computation")
    );
    assert!(first_error("let n = vm.count + 1; empty()").contains("only `ui.state(<literal>)`"));
    assert!(
        first_error("button(\"x\").on_press(|| println!())")
            .contains("closures with logic are not allowed")
    );
    assert!(first_error("column![]").contains("unknown container macro"));
}

#[test]
fn requires_logic_attribute() {
    let src = "#[rn::screen]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { empty() }";
    assert!(screens(src).pop().unwrap().is_err());
}

#[test]
fn error_spans_cover_the_whole_expression() {
    let src = "#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View {\n    text(format!(\"{}\", vm.x))\n}";
    let e = screens(src).pop().unwrap().err().unwrap();
    let (start, end) = (e.span().start(), e.span().end());
    assert_eq!((start.line, start.column), (3, 9));
    assert!(
        end.column > start.column + 10,
        "span should cover `format!(..)`, got {start:?}..{end:?}"
    );
}

#[test]
fn platform_scope_argument() {
    let scope = |s: &str| platform_scope_from_attr(s.parse().unwrap());
    assert!(!scope("").unwrap());
    assert!(!scope("scope = \"app\"").unwrap());
    assert!(scope("scope = \"ui\"").unwrap());
    assert!(
        scope("scope = \"screen\"")
            .unwrap_err()
            .to_string()
            .contains("\"app\" or \"ui\"")
    );
    assert!(scope("lifetime = \"ui\"").is_err());
}

#[test]
fn busy_is_a_condition_only_on_ui() {
    let s = screens(
        "#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { button(\"x\").enabled(!ui.busy()) }",
    )
    .pop()
    .unwrap()
    .unwrap();
    assert!(s.uses_busy());
    assert!(!screens(OK).pop().unwrap().unwrap().uses_busy());
    assert!(first_error("if vm.busy() { empty() } else { empty() }").contains("condition is"));
}

#[test]
fn layout_modifiers_and_components() {
    let s = screens(
        r#"#[rn::screen(logic = C)]
pub fn c(vm: &Vm, ui: &Ui<Ev>) -> View {
    hstack![
        text(&vm.a).style(TextStyle::Title).color(rgb(0x112233)).heading().flex(1.0),
        card(&vm.b, vm.ok, ui.send(Ev::Go)).padding(8.0),
    ]
    .gap(12.0)
    .justify(Justify::SpaceBetween)
    .align(Align::Center)
    .wrap()
    .background(rgb(0xFFFFFF))
}"#,
    )
    .pop()
    .unwrap()
    .unwrap();
    let Node::Flex {
        direction,
        gap,
        justify,
        align,
        wrap,
        children,
        mods,
    } = &s.body
    else {
        panic!("{:?}", s.body)
    };
    assert_eq!(
        (*direction, *gap, *justify, *align, *wrap),
        (
            Direction::Row,
            12.0,
            Justify::SpaceBetween,
            Some(Align::Center),
            true
        )
    );
    assert_eq!(mods.background, Some(0xFFFFFF));
    assert!(
        matches!(&children[0], Node::Text { style: TextStyle::Title, color: Some(0x112233), heading: true, mods, .. } if mods.flex == Some(1.0))
    );
    let Node::Component {
        name, args, mods, ..
    } = &children[1]
    else {
        panic!()
    };
    assert_eq!(
        (name.as_str(), args.len(), mods.padding_h),
        ("card", 3, 8.0)
    );
    assert!(matches!(args[2], Arg::Handler(Handler::Send { .. })));
    assert_eq!(component_calls(&s.body).len(), 1);

    let f: syn::File = syn::parse_str(
        "#[rn::component]\npub fn card(title: Str, ok: bool, go: Handler) -> View { button(title).enabled(ok).on_press(go) }",
    )
    .unwrap();
    let (c, _) = components_in_file(&f).pop().unwrap();
    let c = c.unwrap();
    assert_eq!(
        c.params.iter().map(|p| p.kind).collect::<Vec<_>>(),
        [ParamKind::Str, ParamKind::Bool, ParamKind::Handler]
    );
    let bad: syn::File =
        syn::parse_str("#[rn::component]\npub fn card(items: Vec<String>) -> View { empty() }")
            .unwrap();
    assert!(
        components_in_file(&bad)
            .pop()
            .unwrap()
            .0
            .unwrap_err()
            .to_string()
            .contains("component parameters must be")
    );
    assert!(first_error("text(\"a\").gap(4.0)").contains("`.gap()` is not supported"));
    assert!(first_error("text(\"a\").background(0xFF)").contains("rgb(0xRRGGBB)"));
}

#[test]
fn touch_area_modifiers() {
    let s = screens(
        "#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { pressable(text(\"i\")).hit_slop(8.0).hit_shape(HitShape::RoundedRect(12.0)).pressed_opacity(0.5).on_press(ui.send(Ev::Go)) }",
    )
    .pop()
    .unwrap()
    .unwrap();
    let Node::Pressable { press, .. } = &s.body else {
        panic!()
    };
    assert_eq!(
        (press.hit_slop, press.hit_shape, press.pressed_opacity),
        (8.0, HitShape::RoundedRect(12.0), Some(0.5))
    );
    assert!(first_error("button(\"a\").hit_shape(HitShape::Star)").contains("HitShape::Circle"));
    assert!(first_error("button(\"a\").pressed_opacity(1.5)").contains("between 0.0 and 1.0"));
    assert!(first_error("button(\"a\").hit_slop(-1.0)").contains("must not be negative"));
    assert!(first_error("text(\"a\").hit_slop(4.0)").contains("`.hit_slop()` is not supported"));
}

#[test]
fn scroll_wraps_one_view() {
    let s = screens(
        "#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { vstack![text(\"t\"), scroll(vstack![text(&vm.a)]).flex(1.0)] }",
    )
    .pop()
    .unwrap()
    .unwrap();
    let Node::Flex { children, .. } = &s.body else {
        panic!()
    };
    assert!(
        matches!(&children[1], Node::Scroll { child, props, mods } if mods.flex == Some(1.0) && !props.horizontal && props.indicators && matches!(**child, Node::Flex { .. }))
    );
    assert!(first_error("scroll(text(\"a\"), text(\"b\"))").contains("wrong number of arguments"));

    let s = screens(
        "#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { scroll(hstack![text(\"a\")]).horizontal().paging().shows_indicators(false).scroll_enabled(!vm.locked) }",
    )
    .pop()
    .unwrap()
    .unwrap();
    let Node::Scroll { props, .. } = &s.body else {
        panic!()
    };
    assert!(props.horizontal && props.paging && !props.indicators);
    assert!(matches!(props.enabled, Some(BoolExpr::Not(_))));
    assert!(first_error("text(\"a\").paging()").contains("`.paging()` is not supported"));
    assert!(first_error("scroll(empty()).shows_indicators(vm.x)").contains("`true` or `false`"));
}

#[test]
fn scroll_events_refs_and_methods() {
    let s = screens(
        r#"#[rn::screen(logic = C)]
pub fn c(vm: &Vm, ui: &Ui<Ev>) -> View {
    let main = ui.scroll_ref();
    vstack![
        button("end").on_press(main.scroll_to_end(true)),
        scroll(text("a"))
            .scroll_ref(&main)
            .content_offset(0.0, 40.0)
            .on_scroll(ui.send_with(Ev::Scrolled))
            .scroll_event_throttle(200.0)
            .on_scroll_begin_drag(ui.send(Ev::Began))
            .on_momentum_scroll_end(ui.send_with(Ev::Settled)),
        button("top").on_press(main.scroll_to(0.0, 0.0, false)),
    ]
}"#,
    )
    .pop()
    .unwrap()
    .unwrap();
    assert_eq!(s.scroll_refs, ["main"]);
    let Node::Flex { children, .. } = &s.body else {
        panic!()
    };
    let Node::Scroll { props, .. } = &children[1] else {
        panic!()
    };
    assert_eq!(props.scroll_ref.as_deref(), Some("main"));
    assert_eq!(
        (props.content_offset, props.throttle_ms),
        (Some((0.0, 40.0)), 200.0)
    );
    let names: Vec<_> = props.events().iter().map(|(n, _)| *n).collect();
    assert_eq!(
        names,
        ["onScroll", "onScrollBeginDrag", "onMomentumScrollEnd"]
    );
    assert!(matches!(
        &children[2],
        Node::Button { press, .. } if matches!(&press.on_press, Some(Handler::Scroll { action: ScrollAction::To { animated: false, .. }, .. }))
    ));
    assert_eq!(handlers(&s.body).len(), 5);

    assert!(first_error("scroll(empty()).scroll_event_throttle(16.0)").contains("at least 50"));
    assert!(
        first_error("button(\"a\").on_press(ui.send_with(Ev::X))").contains("use `ui.send(..)`")
    );
    assert!(
        first_error("button(\"a\").on_press(nope.scroll_to_end(true))").contains("ui.scroll_ref()")
    );
    assert!(first_error("scroll(empty()).scroll_ref(&nope)").contains("ui.scroll_ref()"));
}

#[test]
fn payload_records_are_checked() {
    let f: syn::File = syn::parse_str(
        r#"
#[derive(uniffi::Record)] pub struct Pos { pub x: f64, pub viewport_width: f64 }
#[derive(uniffi::Record)] pub struct Bad { pub x: f64, pub label: String }
#[derive(uniffi::Enum)] pub enum Ev { Plain, Settled(Pos), Wrong(Bad), Num(f64) }
"#,
    )
    .unwrap();
    let mut t = LogicTypes::default();
    scan_logic(&f, &mut t);
    let (rec, fields) = t.payload_record("Ev", "Settled").unwrap();
    assert_eq!((rec, fields.len()), ("Pos", 2));
    assert!(
        t.payload_record("Ev", "Plain")
            .unwrap_err()
            .contains("carries no data")
    );
    assert!(
        t.payload_record("Ev", "Wrong")
            .unwrap_err()
            .contains("Bad::label")
    );
    assert!(
        t.payload_record("Ev", "Num")
            .unwrap_err()
            .contains("must carry one")
    );
    assert!(t.payload_record("Ev", "Missing").is_err());
}

#[test]
fn snapping_and_deceleration() {
    let s = screens(
        "#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { scroll(empty()).snap_to_offsets(&[400.0, 250.0]).snap_to_start(false).snap_to_alignment(SnapAlign::Center).disable_interval_momentum().deceleration_rate(Deceleration::Fast) }",
    )
    .pop()
    .unwrap()
    .unwrap();
    let Node::Scroll { props, .. } = &s.body else {
        panic!()
    };
    assert_eq!(props.snap, Some(SnapPoints::Offsets(vec![250.0, 400.0])));
    assert_eq!(
        (props.snap_align, props.snap_to_start, props.snap_to_end),
        (SnapAlign::Center, false, true)
    );
    assert!(props.disable_interval_momentum);
    assert_eq!(props.deceleration, Some(DECELERATION_FAST));
    assert!(first_error("scroll(empty()).snap_to_interval(0.0)").contains("greater than 0"));
    assert!(first_error("scroll(empty()).snap_to_offsets(&[])").contains("at least one"));
    assert!(
        first_error("scroll(empty()).deceleration_rate(Deceleration::Rate(1.5))")
            .contains("between 0 and 1")
    );
    assert!(first_error("text(\"a\").snap_to_interval(10.0)").contains("not supported"));
}

#[test]
fn pull_to_refresh() {
    let s = screens(
        "#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { scroll(empty()).on_refresh(ui.send(Ev::Reload)).refreshing(vm.loading).refresh_tint(rgb(0x2563EB)).refresh_title(tr!(\"pull\")).refresh_enabled(!ui.busy()) }",
    )
    .pop()
    .unwrap()
    .unwrap();
    let Node::Scroll { props, .. } = &s.body else {
        panic!()
    };
    assert!(matches!(props.on_refresh, Some(Handler::Send { .. })));
    assert!(matches!(props.refreshing, Some(BoolExpr::VmField(_))));
    assert_eq!(props.refresh_tint, Some(0x2563EB));
    assert!(props.refresh_title.is_some() && props.refresh_enabled.is_some());
    assert_eq!(handlers(&s.body).len(), 1);
    assert_eq!(s.tr_keys().len(), 1);
    assert!(
        first_error("scroll(empty()).horizontal().on_refresh(ui.send(Ev::R))")
            .contains("vertical scroll views")
    );
    assert!(
        first_error("scroll(empty()).on_refresh(ui.send(Ev::R)).horizontal()")
            .contains("vertical scroll views")
    );
    assert!(
        first_error("scroll(empty()).on_refresh(ui.send_with(Ev::R))").contains("carries no data")
    );
}

#[test]
fn content_insets_and_centring() {
    let s = screens(
        "#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { scroll(empty()).content_inset(40.0, 0.0, 80.0, 0.0).scroll_indicator_insets(40.0, 0.0, 80.0, 4.0).center_content() }",
    )
    .pop()
    .unwrap()
    .unwrap();
    let Node::Scroll { props, .. } = &s.body else {
        panic!()
    };
    let ci = props.content_inset.unwrap();
    assert_eq!(
        (ci.top, ci.left, ci.bottom, ci.right),
        (40.0, 0.0, 80.0, 0.0)
    );
    assert_eq!(props.indicator_insets.unwrap().right, 4.0);
    assert!(props.center_content);
    assert_eq!(props.bounces, None);
    assert!(
        first_error("scroll(empty()).content_inset(-1.0, 0.0, 0.0, 0.0)")
            .contains("must not be negative")
    );
    assert!(first_error("text(\"a\").content_inset(1.0, 0.0, 0.0, 0.0)").contains("not supported"));
    assert!(first_error("text(\"a\").center_content()").contains("not supported"));
}

#[test]
fn edge_behaviour() {
    let s = screens(
        "#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { scroll(empty()).bounces(false).always_bounce(true) }",
    )
    .pop()
    .unwrap()
    .unwrap();
    let Node::Scroll { props, .. } = &s.body else {
        panic!()
    };
    assert_eq!(
        (props.bounces, props.always_bounce),
        (Some(false), Some(true))
    );
    assert!(first_error("scroll(empty()).bounces(vm.flag)").contains("true"));
    assert!(first_error("text(\"a\").bounces(false)").contains("not supported"));
}

#[test]
fn navigation_handlers_and_title() {
    let s = screens(
        r#"#[rn::screen(logic = C)]
pub fn c(vm: &Vm, ui: &Ui<Ev>) -> View {
    ui.title(&vm.name);
    vstack![
        button("a").on_press(ui.push_with(detail, (&vm.id, 2))),
        button("b").on_press(ui.present(new_item)),
        button("c").on_press(ui.send(Ev::Save).then_if(vm.saved, ui.dismiss())),
        button("d").on_press(ui.pop_to_root()),
    ]
}"#,
    )
    .pop()
    .unwrap()
    .unwrap();
    assert!(matches!(&s.title, Some(StrExpr::VmField(p)) if p == &["name"]));
    let hs = handlers(&s.body);
    assert!(
        hs.iter()
            .any(|h| matches!(h, Handler::Push(r) if r.screen == "detail" && r.args.len() == 2))
    );
    assert!(
        hs.iter().any(
            |h| matches!(h, Handler::Present(r) if r.screen == "new_item" && r.args.is_empty())
        )
    );
    assert!(
        hs.iter()
            .any(|h| matches!(h, Handler::Then { cond: Some(_), .. }))
    );
    // Nested handlers of `then` are visited too (checked like any other handler).
    assert!(hs.iter().any(|h| matches!(h, Handler::Dismiss)));
    assert!(hs.iter().any(|h| matches!(h, Handler::PopToRoot)));
    assert!(
        first_error("button(\"a\").on_press(ui.pop().then(ui.pop()))").contains("follows `ui.send")
    );
    assert!(
        first_error("button(\"a\").on_press(ui.push_with(detail))")
            .contains("push_with(screen, args)")
    );
}

#[test]
fn app_root() {
    let f = |src: &str| {
        app_in_file(&syn::parse_file(src).unwrap())
            .unwrap()
            .map(|(r, _, _)| r)
    };
    let r = f("#[rn::app]\npub fn app() -> App { tabs![tab(a, \"A\"), tab(b, tr!(\"t.b\"))] }")
        .unwrap();
    assert_eq!(r.roots(), ["a", "b"]);
    assert_eq!(r.tr_keys()[0].0, "t.b");
    assert!(
        matches!(f("#[rn::app]\npub fn app() -> App { stack(home) }").unwrap(), AppRoot::Stack(s) if s == "home")
    );
    let e = f("#[rn::app]\npub fn app() -> App { tabs![tab(a, \"A\")] }").unwrap_err();
    assert!(e.to_string().contains("at least two"));
    // Deep links chained on the root, in order.
    let (_, links, _) = app_in_file(&syn::parse_file("#[rn::app]\npub fn app() -> App { stack(home).link(\"p/{id}\", detail).link(\"s\", settings) }").unwrap()).unwrap().unwrap();
    assert_eq!(
        links
            .iter()
            .map(|l| (l.pattern.as_str(), l.screen.as_str()))
            .collect::<Vec<_>>(),
        [("p/{id}", "detail"), ("s", "settings")]
    );
    assert_eq!(links[0].params(), ["id"]);
    let e = app_in_file(
        &syn::parse_file("#[rn::app]\npub fn app() -> App { stack(home).link(\"/p\", detail) }")
            .unwrap(),
    )
    .unwrap()
    .unwrap_err();
    assert!(e.to_string().contains("without leading or trailing"), "{e}");
    // A gate with links, in any order.
    let (_, links, gate) = app_in_file(&syn::parse_file("#[rn::app]\npub fn app() -> App { tabs![tab(a, \"A\"), tab(b, \"B\")].link(\"p\", a).gate(app_logic::signed_in, sign_in) }").unwrap()).unwrap().unwrap();
    let gate = gate.unwrap();
    assert_eq!((gate.check.as_str(), gate.screen.as_str(), links.len()), ("signed_in", "sign_in", 1));
    let e = app_in_file(&syn::parse_file("#[rn::app]\npub fn app() -> App { stack(a).gate(x, s).gate(y, t) }").unwrap())
        .unwrap()
        .unwrap_err();
    assert!(e.to_string().contains("one `.gate(..)`"), "{e}");
}

#[test]
fn list_rows_and_payload_events() {
    let s = screens(
        r#"#[rn::screen(logic = C)]
pub fn c(vm: &Vm, ui: &Ui<Ev>) -> View {
    list(&vm.sets, |set| {
        hstack![text(&set.name), button("x").on_press(ui.send(Ev::Delete(set.id.clone())))]
    })
    .header(text(&vm.title))
    .separator(empty())
    .on_end_reached(ui.send(Ev::More))
    .end_reached_threshold(1.0)
    .content_padding(16.0)
}"#,
    )
    .pop()
    .unwrap()
    .unwrap();
    let Node::List {
        items,
        row,
        props,
        body,
        ..
    } = &s.body
    else {
        panic!("{:?}", s.body)
    };
    assert_eq!(
        (items.as_slice(), row.as_str()),
        (&["sets".to_string()][..], "set")
    );
    assert!(props.header.is_some() && props.separator.is_some() && props.on_end_reached.is_some());
    assert_eq!(props.end_threshold, 1.0);
    let Node::Flex { children, .. } = &**body else {
        panic!()
    };
    assert!(
        matches!(&children[0], Node::Text { text: StrExpr::VmField(p), .. } if p == &["@set", "name"])
    );
    assert!(handlers(&s.body).iter().any(|h| matches!(h, Handler::Send { variant, args, .. } if variant == "Delete" && matches!(args.as_slice(), [Arg::Field(p)] if p == &["@set", "id"]))));
    // Row fields only inside the row; the row itself is not a value.
    assert!(first_error("text(&set.name)").contains("must start at `vm` or a list row"));
    first_error("list(&vm.sets, |s| text(&s))");
    assert!(first_error("list(&vm.sets, |a, b| empty())").contains("one parameter"));
}

#[test]
fn text_input() {
    let s = screens(
        r#"#[rn::screen(logic = C)]
pub fn c(vm: &Vm, ui: &Ui<Ev>) -> View {
    input(&vm.email)
        .placeholder(tr!("email"))
        .on_change(ui.send_with(Ev::EmailChanged))
        .on_submit(ui.send(Ev::Save))
        .keyboard(Keyboard::Email)
        .capitalize(Capitalize::None)
        .autocorrect(false)
        .return_key(ReturnKey::Go)
        .max_length(40)
        .enabled(!ui.busy())
        .auto_focus()
}"#,
    )
    .pop()
    .unwrap()
    .unwrap();
    let Node::Input { props, .. } = &s.body else {
        panic!()
    };
    assert_eq!(
        (
            props.keyboard,
            props.capitalize,
            props.autocorrect,
            props.return_key,
            props.max_length
        ),
        (
            Keyboard::Email,
            Capitalize::None,
            Some(false),
            ReturnKey::Go,
            Some(40)
        )
    );
    assert!(matches!(props.on_change, Some(Handler::SendWith { .. })) && props.auto_focus);
    assert_eq!(s.tr_keys()[0].0, "email");
    assert!(first_error("input(&vm.a).on_change(ui.send(Ev::A))").contains("sends the new text"));
    assert!(first_error("input(&vm.a).secure().multiline()").contains("single-line"));
    assert!(first_error("input(&vm.a).max_length(0.5)").contains("whole number"));
}

#[test]
fn images_and_tab_icons() {
    let s = screens(
        "#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { vstack![asset_image(\"logo\").resize(Resize::Contain).tint(rgb(0x111111)), image(&vm.url)] }",
    )
    .pop()
    .unwrap()
    .unwrap();
    let Node::Flex { children, .. } = &s.body else {
        panic!()
    };
    assert!(
        matches!(&children[0], Node::Image { src: ImageSrc::Asset { name, .. }, resize: Resize::Contain, tint: Some(0x111111), .. } if name == "logo")
    );
    assert!(matches!(
        &children[1],
        Node::Image {
            src: ImageSrc::Url(StrExpr::VmField(_)),
            ..
        }
    ));
    assert!(first_error("asset_image(\"Logo\")").contains("lowercase"));
    // A name from the view model chooses the image at run time.
    let s = screens("#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { asset_image(&vm.name) }").pop().unwrap().unwrap();
    assert!(matches!(s.body, Node::Image { src: ImageSrc::AssetNamed(_), .. }), "{:?}", s.body);
    let (r, _, _) = app_in_file(&syn::parse_file("#[rn::app]\npub fn app() -> App { tabs![tab(a, \"A\").icon(\"tab_a\"), tab(b, \"B\")] }").unwrap()).unwrap().unwrap();
    let AppRoot::Tabs(t) = r else { panic!() };
    assert_eq!(
        (t[0].icon.as_deref(), t[1].icon.as_deref()),
        (Some("tab_a"), None)
    );
}

#[test]
fn dialogs_and_links() {
    let s = screens(
        r#"#[rn::screen(logic = C)]
pub fn c(vm: &Vm, ui: &Ui<Ev>) -> View {
    ui.alert(vm.failed, tr!("error"), &vm.error, tr!("ok"), ui.send(Ev::Seen));
    vstack![
        button("a").on_press(ui.confirm_destructive(tr!("t"), tr!("m"), tr!("del"), tr!("cancel"), ui.send(Ev::Delete).then(ui.pop()))),
        button("b").on_press(ui.confirm("T", "M", "Go", "No", ui.send(Ev::Go))),
        button("c").on_press(ui.open_url(&vm.url)),
    ]
}"#,
    )
    .pop()
    .unwrap()
    .unwrap();
    let c = s.confirms();
    assert_eq!(
        (c.len(), c[0].destructive, c[1].destructive, c[1].id),
        (2, true, false, 1)
    );
    assert_eq!(s.alerts.len(), 1);
    let keys: Vec<_> = s.tr_keys().into_iter().map(|(k, _)| k).collect();
    for k in ["error", "ok", "t", "m", "del", "cancel"] {
        assert!(keys.contains(&k.to_string()), "{k} in {keys:?}");
    }
    assert!(
        handlers(&s.body)
            .iter()
            .any(|h| matches!(h, Handler::OpenUrl(_)))
    );
    assert!(
        first_error("button(\"a\").on_press(ui.confirm(\"t\", \"m\", ui.send(Ev::A)))")
            .contains("cancel_label")
    );
}

#[test]
fn on_appear_statement() {
    let s = screens("#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View {\n    ui.on_appear(ui.send(Ev::Load));\n    empty()\n}")
        .pop()
        .unwrap()
        .unwrap();
    assert!(matches!(&s.on_appear, Some(Handler::Send { variant, .. }) if variant == "Load"));
    let e = screens("#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View {\n    ui.on_appear(ui.send(Ev::A));\n    ui.on_appear(ui.send(Ev::B));\n    empty()\n}")
        .pop()
        .unwrap()
        .unwrap_err();
    assert!(e.to_string().contains("one `ui.on_appear"));
}

#[test]
fn on_disappear_statement() {
    let s = screens("#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View {\n    ui.on_appear(ui.send(Ev::Shown));\n    ui.on_disappear(ui.send(Ev::Hidden));\n    empty()\n}")
        .pop()
        .unwrap()
        .unwrap();
    assert!(matches!(&s.on_appear, Some(Handler::Send { variant, .. }) if variant == "Shown"));
    assert!(matches!(&s.on_disappear, Some(Handler::Send { variant, .. }) if variant == "Hidden"));
    let e = screens("#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View {\n    ui.on_disappear(ui.send(Ev::A));\n    ui.on_disappear(ui.send(Ev::B));\n    empty()\n}")
        .pop()
        .unwrap()
        .unwrap_err();
    assert!(e.to_string().contains("one `ui.on_disappear"));
}

#[test]
fn theme_tokens_and_styles() {
    let file: syn::File = syn::parse_str(
        r#"
#[rn::theme]
pub mod theme {
    pub const PRIMARY: Color = rgb(0x4F46E5).dark(0x818CF8);
    pub const MUTED: Color = rgb(0x4B5563);
    pub const SPACE: f64 = 12.0;
    pub const LABEL: Font = font(13.0, 18.0).weight(Weight::Semibold);
    #[rn::style]
    pub fn card(v: View) -> View { v.padding(SPACE).background(PRIMARY).corner_radius(8.0) }
}
#[rn::style]
pub fn label(v: View) -> View { v.font(theme::LABEL).color(theme::MUTED) }
"#,
    )
    .unwrap();
    let mut t = Theme::default();
    assert!(scan_theme(&file, "lib.rs", &mut t).is_empty());
    assert_eq!(t.color_value("PRIMARY"), Some(TOKEN_BASE));
    assert_eq!(t.color_value("MUTED"), Some(0x4B5563));
    set_theme(Some(t));
    let s = screens("#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { vstack![text(&vm.a).apply(theme::label)].apply(theme::card).padding_v(4.0) }")
        .pop()
        .unwrap()
        .unwrap();
    let Node::Flex { mods, children, .. } = &s.body else {
        panic!()
    };
    // The style's modifiers, then the ones after `.apply`.
    assert_eq!(
        (
            mods.padding_h,
            mods.padding_v,
            mods.background,
            mods.corner_radius
        ),
        (12.0, 4.0, Some(TOKEN_BASE), Some(8.0))
    );
    assert!(
        matches!(&children[0], Node::Text { font: Some(f), color: Some(0x4B5563), .. } if f.weight == 600 && f.size == 13.0)
    );
    assert!(
        first_error("text(\"a\").color(theme::NOPE)")
            .contains("is not a design token")
    );
    assert!(first_error("text(\"a\").apply(nope)").contains("not a `#[rn::style]` function"));
    assert!(first_error("text(\"a\").padding(theme::PRIMARY)").contains("not a number"));
    set_theme(None);
    // Macro mode: tokens are not known yet and are accepted.
    assert!(screens("#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { text(\"a\").color(theme::X).apply(y) }").pop().unwrap().is_ok());
    let bad: syn::File = syn::parse_str("#[rn::theme] mod theme { pub const A: Color = rgb(0x1).dark(0x2).dark(0x3); pub const B: Font = font(20.0, 10.0); }").unwrap();
    assert_eq!(scan_theme(&bad, "lib.rs", &mut Theme::default()).len(), 2);
}

#[test]
fn tokens_and_styles_come_from_any_file_with_unique_names() {
    // theme/colors.rs, theme/styles.rs and a screen module's own styles: plain consts, no wrapper.
    let colors: syn::File = syn::parse_str(
        "use realnative::prelude::*;\npub const PRIMARY: Color = rgb(0x4F46E5).dark(0x818CF8);\npub const SPACE: f64 = 12.0;\npub const PAGES: usize = 3; // not a token type: left to rustc",
    )
    .unwrap();
    let styles: syn::File =
        syn::parse_str("#[rn::style]\npub fn card(v: View) -> View { v.padding(SPACE).background(PRIMARY) }").unwrap();
    let screen_styles: syn::File = syn::parse_str(
        "pub const THUMB: f64 = 56.0;\n#[rn::style]\npub fn thumb(v: View) -> View { v.width(THUMB).height(THUMB) }",
    )
    .unwrap();
    let mut t = Theme::default();
    assert!(scan_theme(&colors, "app-ui/src/theme/colors.rs", &mut t).is_empty());
    assert!(scan_theme(&styles, "app-ui/src/theme/styles.rs", &mut t).is_empty());
    assert!(scan_theme(&screen_styles, "app-ui/src/sets/styles.rs", &mut t).is_empty());
    assert_eq!(t.color_value("PRIMARY"), Some(TOKEN_BASE));
    assert!(!t.tokens.contains_key("PAGES"));
    assert_eq!(t.defined["THUMB"], ("app-ui/src/sets/styles.rs".to_string(), 1));
    // Rescanning the same file is not a conflict; the same name in another file is.
    assert!(scan_theme(&colors, "app-ui/src/theme/colors.rs", &mut t).is_empty());
    let clash: syn::File = syn::parse_str("pub const SPACE: f64 = 8.0;\n#[rn::style]\npub fn card(v: View) -> View { v }").unwrap();
    let errs = scan_theme(&clash, "app-ui/src/profile/styles.rs", &mut t);
    assert_eq!(errs.len(), 2);
    assert!(errs[0].to_string().contains("`SPACE` is already defined in app-ui/src/theme/colors.rs:3"));
    assert!(errs[1].to_string().contains("`card` is already defined in app-ui/src/theme/styles.rs:2"));
    set_theme(Some(t));
    let s = screens("#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { image(&vm.a).apply(styles::thumb).apply(theme::card) }")
        .pop()
        .unwrap()
        .unwrap();
    let Node::Image { mods, .. } = &s.body else { panic!("{:?}", s.body) };
    assert_eq!((mods.width, mods.padding_h, mods.background), (Some(56.0), 12.0, Some(TOKEN_BASE)));
    set_theme(None);
}

#[test]
fn box_style_properties() {
    let s = screens(
        "#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { vstack![].margin_h(8.0).margin_v(4.0).min_width(10.0).max_width(300.0).min_height(20.0).max_height(400.0).aspect_ratio(1.5).border(1.0, rgb(0xE5E7EB)).clip().opacity(0.5).shadow(rgb(0x111827), 0.1, 6.0, 0.0, 2.0).gradient_horizontal(rgb(0x4F46E5), rgb(0x7C3AED)).offset(2.0, -3.0) }",
    )
    .pop()
    .unwrap()
    .unwrap();
    let m = s.body.mods().unwrap();
    assert_eq!(
        (
            m.margin_h,
            m.margin_v,
            m.min_width,
            m.max_width,
            m.min_height,
            m.max_height
        ),
        (8.0, 4.0, Some(10.0), Some(300.0), Some(20.0), Some(400.0))
    );
    assert_eq!(
        (m.aspect_ratio, m.border, m.clip, m.opacity),
        (Some(1.5), Some((1.0, 0xE5E7EB)), true, Some(0.5))
    );
    assert_eq!(
        m.shadow,
        Some(Shadow {
            color: 0x111827,
            opacity: 0.1,
            radius: 6.0,
            x: 0.0,
            y: 2.0
        })
    );
    assert_eq!(
        (m.gradient, m.offset),
        (Some((0x4F46E5, 0x7C3AED, true)), Some((2.0, -3.0)))
    );
    assert!(first_error("vstack![].opacity(1.5)").contains("between 0.0 and 1.0"));
    assert!(first_error("vstack![].aspect_ratio(0.0)").contains("> 0"));
    assert!(first_error("vstack![].border(-1.0, rgb(0x0))").contains("negative"));
}

#[test]
fn animations() {
    let s = screens(
        "#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { vstack![show_if(vm.open, text(&vm.a)).transition(Transition::Slide(Edge::Bottom)).animation(spring(0.4, 0.8)), text(&vm.b).scale(0.9).rotate_when(vm.open, 180.0).opacity_when(vm.busy, 0.5).animation(ease_out(150.0))].animate_size(linear(100.0)) }",
    )
    .pop()
    .unwrap()
    .unwrap();
    let Node::Flex { children, mods, .. } = &s.body else {
        panic!()
    };
    assert_eq!(mods.animate_size, Some(Anim::Linear(100.0)));
    assert!(
        matches!(&children[0], Node::Visible { transition: Transition::SlideBottom, anim: Anim::Spring { response, damping }, .. } if *response == 0.4 && *damping == 0.8)
    );
    let m = children[1].mods().unwrap();
    assert_eq!(
        (m.scale, m.effects.len(), m.anim),
        (Some(0.9), 2, Some(Anim::EaseOut(150.0)))
    );
    assert!(first_error("text(\"a\").animation(spring(0.4, 1.5))").contains("damping"));
    assert!(first_error("text(\"a\").animation(ease_in(0.0))").contains("> 0"));
    assert!(
        first_error("show_if(vm.a, empty()).transition(Transition::Spin)")
            .contains("Transition::Fade")
    );
}

#[test]
fn progress_bar_reads_a_number_field() {
    let s = screens(
        "#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { list(&vm.sets, |set| progress_bar(set.done).tint(rgb(0x7EC49D)).height(6.0)) }",
    )
    .pop()
    .unwrap()
    .unwrap();
    let Node::List { body, .. } = &s.body else { panic!() };
    let Node::Progress { value, tint, mods, .. } = &**body else { panic!("{body:?}") };
    assert_eq!((value, *tint, mods.height), (&NumRef::Field(vec!["@set".into(), "done".into()]), Some(0x7EC49D), Some(6.0)));
    assert!(first_error("progress_bar(0.5)").contains("vm"), "{}", first_error("progress_bar(0.5)"));
}

#[test]
fn str_tokens_are_fixed_text() {
    let icons: syn::File = syn::parse_str("pub const MORE: &str = \"\\u{e81d}\";\npub const GAP: f64 = 4.0;").unwrap();
    let mut t = Theme::default();
    assert!(scan_theme(&icons, "app-ui/src/theme/icons.rs", &mut t).is_empty());
    set_theme(Some(t));
    let s = screens("#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { hstack![text(icons::MORE), text(MORE)] }")
        .pop()
        .unwrap()
        .unwrap();
    let Node::Flex { children, .. } = &s.body else { panic!() };
    for c in children {
        assert!(matches!(c, Node::Text { text: StrExpr::Literal(v), .. } if v == "\u{e81d}"), "{c:?}");
    }
    assert!(first_error("text(icons::GAP)").contains("not a `&str`"));
    assert!(first_error("text(icons::NOPE)").contains("is not a design token"));
    set_theme(None);
}

#[test]
fn text_lines_case_and_spacing() {
    let s = screens("#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { text(&vm.a).max_lines(1).uppercase().letter_spacing(0.5) }")
        .pop()
        .unwrap()
        .unwrap();
    let Node::Text { opts, .. } = &s.body else { panic!() };
    assert_eq!(opts, &TextOpts { max_lines: Some(1), uppercase: true, letter_spacing: Some(0.5), markdown: false, align: None, ..Default::default() });
    assert!(first_error("text(\"a\").max_lines(0)").contains("at least 1"));
    // Icons-only tab bar.
    let (r, _, _) = app_in_file(&syn::parse_file("#[rn::app]\npub fn app() -> App { tabs![tab(a, \"A\").icon(\"a\"), tab(b, \"B\").icon(\"b\")].show_labels(false) }").unwrap()).unwrap().unwrap();
    let AppRoot::Tabs(t) = r else { panic!() };
    assert!(t.iter().all(|t| !t.show_label));
    let e = app_in_file(&syn::parse_file("#[rn::app]\npub fn app() -> App { stack(a).show_labels(false) }").unwrap()).unwrap().unwrap_err();
    assert!(e.to_string().contains("applies to `tabs!"), "{e}");
}

#[test]
fn each_is_a_non_lazy_list() {
    let s = screens("#[rn::screen(logic = C)]\npub fn c(vm: &Vm, ui: &Ui<Ev>) -> View { scroll(vstack![each(&vm.levels, |l| text(&l.name))]) }")
        .pop()
        .unwrap()
        .unwrap();
    let Node::Scroll { child, .. } = &s.body else { panic!() };
    let Node::Flex { children, .. } = &**child else { panic!() };
    assert!(matches!(&children[0], Node::List { props, row, .. } if props.each && row == "l"));
}
