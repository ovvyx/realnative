use app_logic::{DeckEvent, DeckVm, FormsEvent, FormsVm, LabEvent, LabVm, ShowcaseEvent, ShowcaseVm};
use cards::{flip_card, swipe_card};
use forms::{checkbox, radio_group, segmented, select, switch};
use realnative::prelude::*;

/// A long page: a fixed header and a scroll view that takes the rest of the screen. Inside it:
/// a horizontal carousel of buttons, a paging scroll view, a nested vertical scroll view, rows.
/// The header shows what the scroll views reported to app logic.
#[rn::screen(logic = Showcase)]
pub fn showcase(vm: &ShowcaseVm, ui: &Ui<ShowcaseEvent>) -> View {
    let locked = ui.state(false);
    let page = ui.scroll_ref();
    let inset = ui.scroll_ref();
    vstack![
        vstack![
            text(tr!("showcase.title"))
                .style(TextStyle::Title)
                .heading(),
            text(&vm.status),
            info(&vm.page_info),
            info(&vm.inner_info),
            info(&vm.scroll_info),
            info(&vm.momentum_info),
            info(&vm.refresh_info),
            info(&vm.inset_info),
            info(&vm.edge_info),
        ]
        .gap(2.0)
        .padding(16.0),
        scroll(
            vstack![
                button(tr!("showcase.first")).on_press(ui.send(ShowcaseEvent::First)),
                hstack![
                    button(tr!("showcase.start_refresh"))
                        .on_press(ui.send(ShowcaseEvent::StartRefresh))
                        .flex(1.0),
                    button(tr!("showcase.finish_refresh"))
                        .on_press(ui.send(ShowcaseEvent::FinishRefresh))
                        .flex(1.0),
                ]
                .gap(8.0),
                hstack![
                    button(tr!("showcase.to_end"))
                        .on_press(page.scroll_to_end(true))
                        .flex(1.0),
                    button(tr!("showcase.flash"))
                        .on_press(page.flash_indicators())
                        .flex(1.0),
                ]
                .gap(8.0),
                // Horizontal scroll inside a vertical one; buttons inside it.
                scroll(
                    hstack![
                        chip("Chip 1", ui.send(ShowcaseEvent::Chip)),
                        chip("Chip 2", ui.send(ShowcaseEvent::Chip)),
                        chip("Chip 3", ui.send(ShowcaseEvent::Chip)),
                        chip("Chip 4", ui.send(ShowcaseEvent::Chip)),
                        chip("Chip 5", ui.send(ShowcaseEvent::Chip)),
                        chip("Chip 6", ui.send(ShowcaseEvent::Chip)),
                        chip("Chip 7", ui.send(ShowcaseEvent::Chip)),
                        chip("Chip 8", ui.send(ShowcaseEvent::Chip)),
                    ]
                    .gap(8.0),
                )
                .horizontal()
                .shows_indicators(false)
                .scroll_enabled(!locked.get()),
                button(tr!("showcase.lock")).on_press(locked.toggle()),
                // Pages as wide as the scroll view; reports the page it rests on.
                scroll(hstack![
                    page_view("Page 1"),
                    page_view("Page 2"),
                    page_view("Page 3")
                ])
                .horizontal()
                .paging()
                .width(300.0)
                .on_momentum_scroll_end(ui.send_with(ShowcaseEvent::PageSettled)),
                // A vertical scroll view inside a vertical one, starting 34 pt down.
                scroll(vstack![
                    text("Inner 1").padding(8.0),
                    text("Inner 2").padding(8.0),
                    text("Inner 3").padding(8.0),
                    text("Inner 4").padding(8.0),
                    text("Inner 5").padding(8.0),
                    text("Inner 6").padding(8.0),
                    text("Inner 7").padding(8.0),
                    text("Inner 8").padding(8.0),
                ],)
                .height(120.0)
                .background(rgb(0xF3F4F6))
                .content_offset(0.0, 34.0)
                .on_content_size_change(ui.send_with(ShowcaseEvent::InnerMeasured))
                .on_scroll_begin_drag(ui.send(ShowcaseEvent::InnerDragBegan))
                .on_scroll_end_drag(ui.send_with(ShowcaseEvent::InnerDragEnded)),
                // Content insets: 40 pt of space above and below the content, inside the scroll range.
                hstack![
                    button(tr!("showcase.scroll_inset_start"))
                        .on_press(inset.scroll_to(0.0, 0.0, true))
                        .flex(1.0),
                    button(tr!("showcase.scroll_inset_end"))
                        .on_press(inset.scroll_to_end(true))
                        .flex(1.0),
                ]
                .gap(8.0),
                scroll(vstack![
                    text("Inset 1").padding(8.0),
                    text("Inset 2").padding(8.0),
                    text("Inset 3").padding(8.0),
                    text("Inset 4").padding(8.0),
                    text("Inset 5").padding(8.0),
                    text("Inset 6").padding(8.0),
                ])
                .height(120.0)
                .background(rgb(0xFEF3C7))
                .content_inset(40.0, 0.0, 40.0, 0.0)
                .scroll_indicator_insets(40.0, 0.0, 40.0, 0.0)
                .scroll_ref(&inset)
                .on_scroll(ui.send_with(ShowcaseEvent::InsetScrolled))
                .on_content_size_change(ui.send_with(ShowcaseEvent::InsetScrolled)),
                // Content narrower than the scroll view, centred; bounces even though it fits.
                scroll(hstack![tile("Centered")])
                    .horizontal()
                    .center_content()
                    .always_bounce(true)
                    .on_scroll(ui.send_with(ShowcaseEvent::CenterScrolled))
                    .scroll_event_throttle(50.0),
                // Edge behaviour (horizontal, so the vertical page never takes the drag): the platform's
                // default and `bounces(false)`.
                scroll(
                    hstack![
                        tile("Bounce 1"),
                        tile("Bounce 2"),
                        tile("Bounce 3"),
                        tile("Bounce 4"),
                        tile("Bounce 5"),
                    ]
                    .gap(8.0)
                )
                .horizontal()
                .shows_indicators(false)
                .on_scroll(ui.send_with(ShowcaseEvent::BounceScrolled))
                .scroll_event_throttle(50.0),
                scroll(
                    hstack![
                        tile("Stiff 1"),
                        tile("Stiff 2"),
                        tile("Stiff 3"),
                        tile("Stiff 4"),
                        tile("Stiff 5"),
                    ]
                    .gap(8.0)
                )
                .horizontal()
                .shows_indicators(false)
                .bounces(false)
                .on_scroll(ui.send_with(ShowcaseEvent::StiffScrolled))
                .scroll_event_throttle(50.0),
                // Snapping: every 100 pt (92-pt tiles + 8-pt gaps), and at fixed offsets.
                scroll(
                    hstack![
                        tile("Snap 1"),
                        tile("Snap 2"),
                        tile("Snap 3"),
                        tile("Snap 4"),
                        tile("Snap 5"),
                        tile("Snap 6"),
                        tile("Snap 7"),
                        tile("Snap 8"),
                        tile("Snap 9"),
                        tile("Snap 10"),
                        tile("Snap 11"),
                        tile("Snap 12"),
                        tile("Snap 13"),
                        tile("Snap 14"),
                        tile("Snap 15"),
                        tile("Snap 16"),
                        tile("Snap 17"),
                        tile("Snap 18"),
                        tile("Snap 19"),
                        tile("Snap 20"),
                        tile("Snap 21"),
                        tile("Snap 22"),
                        tile("Snap 23"),
                        tile("Snap 24"),
                        tile("Snap 25"),
                        tile("Snap 26"),
                        tile("Snap 27"),
                        tile("Snap 28"),
                        tile("Snap 29"),
                        tile("Snap 30"),
                        tile("Snap 31"),
                        tile("Snap 32"),
                        tile("Snap 33"),
                        tile("Snap 34"),
                        tile("Snap 35"),
                        tile("Snap 36"),
                        tile("Snap 37"),
                        tile("Snap 38"),
                        tile("Snap 39"),
                        tile("Snap 40")
                    ]
                    .gap(8.0)
                )
                .horizontal()
                .shows_indicators(false)
                .snap_to_interval(100.0),
                scroll(
                    hstack![
                        tile("Offset 1"),
                        tile("Offset 2"),
                        tile("Offset 3"),
                        tile("Offset 4"),
                        tile("Offset 5"),
                        tile("Offset 6"),
                        tile("Offset 7"),
                        tile("Offset 8"),
                        tile("Offset 9"),
                        tile("Offset 10")
                    ]
                    .gap(8.0)
                )
                .horizontal()
                .shows_indicators(false)
                .snap_to_offsets(&[250.0, 400.0]),
                // The same fling travels less with a fast deceleration rate.
                scroll(
                    hstack![
                        tile("Normal 1"),
                        tile("Normal 2"),
                        tile("Normal 3"),
                        tile("Normal 4"),
                        tile("Normal 5"),
                        tile("Normal 6"),
                        tile("Normal 7"),
                        tile("Normal 8"),
                        tile("Normal 9"),
                        tile("Normal 10"),
                        tile("Normal 11"),
                        tile("Normal 12"),
                        tile("Normal 13"),
                        tile("Normal 14"),
                        tile("Normal 15"),
                        tile("Normal 16"),
                        tile("Normal 17"),
                        tile("Normal 18"),
                        tile("Normal 19"),
                        tile("Normal 20")
                    ]
                    .gap(8.0)
                )
                .horizontal()
                .shows_indicators(false),
                scroll(
                    hstack![
                        tile("Fast 1"),
                        tile("Fast 2"),
                        tile("Fast 3"),
                        tile("Fast 4"),
                        tile("Fast 5"),
                        tile("Fast 6"),
                        tile("Fast 7"),
                        tile("Fast 8"),
                        tile("Fast 9"),
                        tile("Fast 10"),
                        tile("Fast 11"),
                        tile("Fast 12"),
                        tile("Fast 13"),
                        tile("Fast 14"),
                        tile("Fast 15"),
                        tile("Fast 16"),
                        tile("Fast 17"),
                        tile("Fast 18"),
                        tile("Fast 19"),
                        tile("Fast 20")
                    ]
                    .gap(8.0)
                )
                .horizontal()
                .shows_indicators(false)
                .deceleration_rate(Deceleration::Fast),
                row("Row 1"),
                row("Row 2"),
                row("Row 3"),
                row("Row 4"),
                row("Row 5"),
                row("Row 6"),
                row("Row 7"),
                row("Row 8"),
                row("Row 9"),
                row("Row 10"),
                row("Row 11"),
                row("Row 12"),
                button(tr!("showcase.last")).on_press(ui.send(ShowcaseEvent::Last)),
                button(tr!("showcase.to_top")).on_press(page.scroll_to(0.0, 0.0, true)),
            ]
            .gap(8.0)
            .padding(16.0),
        )
        .flex(1.0)
        .scroll_ref(&page)
        .on_scroll(ui.send_with(ShowcaseEvent::MainScrolled))
        .scroll_event_throttle(100.0)
        .on_momentum_scroll_begin(ui.send(ShowcaseEvent::MomentumBegan))
        .on_momentum_scroll_end(ui.send(ShowcaseEvent::MomentumEnded))
        .on_refresh(ui.send(ShowcaseEvent::Refresh))
        .refreshing(vm.refreshing)
        .refresh_tint(rgb(0x2563EB))
        .refresh_title(tr!("showcase.pull"))
        .refresh_enabled(!locked.get()),
    ]
}

#[rn::component]
pub fn info(value: Str) -> View {
    text(value).style(TextStyle::Caption).color(rgb(0x374151))
}

#[rn::component]
pub fn row(title: Str) -> View {
    text(title)
        .padding(16.0)
        .background(rgb(0xF3F4F6))
        .corner_radius(8.0)
}

#[rn::component]
pub fn chip(title: Str, go: Handler) -> View {
    button(title).on_press(go)
}

#[rn::component]
pub fn page_view(title: Str) -> View {
    vstack![text(title).style(TextStyle::Headline)]
        .justify(Justify::Center)
        .align(Align::Center)
        .width(300.0)
        .height(120.0)
        .background(rgb(0xDBEAFE))
}

#[rn::component]
pub fn tile(title: Str) -> View {
    vstack![text(title).style(TextStyle::Caption)]
        .justify(Justify::Center)
        .align(Align::Center)
        .width(92.0)
        .height(48.0)
        .background(rgb(0xE0E7FF))
        .corner_radius(8.0)
}

/// A native container that only places its content (twins in `native/ios/Views`,
/// `native/android/views`): its content gets the size it asks for, as inside any native view.
#[rn::native_view]
pub fn plain_frame(content: View) -> View;

/// The layout lab: the shapes that must lay out the same on iOS and Android, checked through their
/// texts (exact on both platforms): a text pushed to a row's end shows the width of what holds the
/// row, the text under a picture shows the picture's height.
/// Open it with `realnative run <platform> --screen layout_lab`.
#[rn::screen(logic = Lab)]
pub fn layout_lab(vm: &LabVm, ui: &Ui<LabEvent>) -> View {
    ui.title("Layout lab");
    vstack![
        // A card inside a native view: its row with a growing spacer takes the whole width.
        plain_frame(
            zstack![
                vstack![].background(rgb(0xEEF0FA)).corner_radius(12.0).absolute_fill(),
                vstack![
                    hstack![text("A1"), vstack![].flex(1.0), text("Mark")].align(Align::Center),
                    text(&vm.body),
                ]
                .gap(4.0)
                .padding(12.0),
            ],
        ),
        // A picture card inside a native view: the picture takes the card's width (aspect ratio
        // kept), never its own pixel size.
        plain_frame(
            vstack![
                asset_image("lab_picture").aspect_ratio(2.0).corner_radius(8.0).clip(),
                hstack![text("Caption"), vstack![].flex(1.0), text("Pic end")],
            ]
            .gap(4.0)
            .padding(8.0)
            .background(rgb(0xEEF0FA)),
        ),
        // A picture in a plain column: as wide as the column (aspect ratio kept).
        vstack![
            asset_image("lab_picture").aspect_ratio(4.0),
            hstack![text("Wide"), vstack![].flex(1.0), text("Wide end")],
        ],
        // The same card in a centred column: a row with a growing child fills the offered width.
        vstack![
            vstack![hstack![text("B1"), vstack![].flex(1.0), text("End")], text(&vm.body)]
                .gap(4.0)
                .padding(12.0)
                .background(rgb(0xEEF0FA)),
        ]
        .align(Align::Center),
        // An icon and a growing column of text in a centred column.
        vstack![
            hstack![
                vstack![].width(32.0).height(32.0).background(rgb(0xF5C94D)),
                vstack![text("Lead title"), text(&vm.body)].gap(2.0).flex(1.0),
            ]
            .gap(8.0)
            .align(Align::Center)
            .padding(8.0)
            .background(rgb(0xFFF1C9)),
        ]
        .align(Align::Center),
        // An overlay whose row grows: as wide as offered.
        vstack![
            zstack![hstack![text("C1"), vstack![].flex(1.0), text("Right")].padding(8.0)]
                .background(rgb(0xE3F2EA)),
        ]
        .align(Align::Center),
        // A column with a spacer in a fixed-height row: as tall as the row.
        hstack![
            vstack![text("Top"), vstack![].flex(1.0), text("Bottom")]
                .padding(8.0)
                .background(rgb(0xEEF0FA)),
            text("Side"),
        ]
        .gap(8.0)
        .height(120.0),
        // No growing child: as wide as its content, on both platforms.
        vstack![
            hstack![text("D1"), text("Tight")].gap(8.0).padding(8.0).background(rgb(0xEEF0FA)),
        ]
        .align(Align::Center),
    ]
    .gap(12.0)
    .padding(16.0)
}

/// One face of a demo card: a word in the middle of a rounded card.
#[rn::component]
pub fn deck_face(word: Str) -> View {
    vstack![text(word).style(TextStyle::Title)]
        .justify(Justify::Center)
        .align(Align::Center)
        .background(rgb(0xE0E7FF))
        .border(1.0, rgb(0xC7D2FE))
        .corner_radius(20.0)
}

/// A stamp over the card while it is dragged to one side.
#[rn::component]
pub fn deck_stamp(label: Str) -> View {
    vstack![
        text(label).style(TextStyle::Headline).color(rgb(0x4338CA)).padding(8.0).border(2.0, rgb(0x4338CA)).corner_radius(8.0),
    ]
    .padding(24.0)
}

/// The `cards` module: swipe the top card right (known) or left (again), tap it to see the back.
/// Open it with `realnative run <platform> --screen card_deck`.
#[rn::screen(logic = Deck)]
pub fn card_deck(vm: &DeckVm, ui: &Ui<DeckEvent>) -> View {
    ui.title("Cards");
    vstack![
        text(&vm.summary),
        if vm.done {
            vstack![
                text("All done"),
                button("Again from the start").on_press(ui.send(DeckEvent::Restart)),
            ]
            .gap(12.0)
            .align(Align::Center)
            .justify(Justify::Center)
            .flex(1.0)
        } else {
            zstack![
                if vm.has_next {
                    deck_face(&vm.next).accessibility_hidden().absolute_fill()
                } else {
                    empty()
                },
                swipe_card(
                    pressable(flip_card(
                        vm.flipped,
                        deck_face(&vm.front),
                        deck_face(&vm.back),
                    ))
                    .on_press(ui.send(DeckEvent::Flip))
                    .pressed_opacity(1.0),
                    vstack![deck_stamp("AGAIN")].align(Align::End),
                    vstack![deck_stamp("KNOWN")].align(Align::Start),
                    "Again",
                    "Known",
                    ui.send(DeckEvent::Again),
                    ui.send(DeckEvent::Known),
                    ui.send(DeckEvent::Released),
                    vm.hint,
                )
                .key(&vm.key),
            ]
            .flex(1.0)
        },
    ]
    .gap(12.0)
    .padding(16.0)
}

/// The `forms` module: each control shows a setting from the logic and changes it; the summary
/// line shows what the logic holds. Open it with `realnative run <platform> --screen form_demo`.
#[rn::screen(logic = Forms)]
pub fn form_demo(vm: &FormsVm, ui: &Ui<FormsEvent>) -> View {
    ui.title("Forms");
    scroll(
        vstack![
            text(&vm.summary).test_id("summary"),
            hstack![
                text("Notifications").flex(1.0),
                switch(vm.notify, ui.send_with(FormsEvent::Notify))
                    .accessibility_label("Notifications")
                    .test_id("notify"),
            ]
            .align(Align::Center),
            checkbox(vm.digest, "Weekly digest", ui.send_with(FormsEvent::Digest)).enabled(vm.notify),
            checkbox(vm.terms, "I accept the terms", ui.send_with(FormsEvent::Terms))
                .tint(rgb(0x2E7D32)),
            text("Size"),
            radio_group(&vm.sizes, &vm.size, ui.send_with(FormsEvent::Size)),
            text("Units"),
            segmented(&vm.units, &vm.unit, ui.send_with(FormsEvent::Unit)),
            text("Country"),
            select(&vm.countries, &vm.country, "Choose a country", ui.send_with(FormsEvent::Country)),
        ]
        .gap(16.0)
        .padding(16.0),
    )
}
