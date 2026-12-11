//! One screen: the trail guide in a PDF view, with the controls app logic drives it with. The look
//! lives in `theme/`.
use app_logic::{ReaderEvent, ReaderVm};
use pdf::pdf_view;
use realnative::prelude::*;

pub mod theme;

#[rn::screen(logic = Reader)]
pub fn reader(vm: &ReaderVm, ui: &Ui<ReaderEvent>) -> View {
    ui.title(tr!("Reader"));
    ui.on_appear(ui.send(ReaderEvent::Appeared));
    vstack![
        vstack![
            text(&vm.title).style(TextStyle::Headline),
            text(&vm.status).style(TextStyle::Caption).color(theme::MUTED),
            if vm.has_message { text(&vm.message).style(TextStyle::Caption).apply(theme::panel) } else { empty() },
        ]
        .gap(theme::SPACE_S)
        .padding(theme::SPACE_M)
        .test_id("header"),
        pdf_view("reader", &vm.path).test_id("pdf").flex(1.0),
        scroll(
            vstack![
                hstack![
                    button(tr!("Previous")).enabled(vm.can_go_back).on_press(ui.send(ReaderEvent::Previous)).flex(1.0),
                    button(tr!("Next")).enabled(vm.can_go_forward).on_press(ui.send(ReaderEvent::Next)).flex(1.0),
                ]
                .gap(theme::SPACE_S),
                hstack![
                    button(tr!("Zoom 200 %")).on_press(ui.send(ReaderEvent::Zoom(2.0))).flex(1.0),
                    button(tr!("Fit")).on_press(ui.send(ReaderEvent::Zoom(1.0))).flex(1.0),
                ]
                .gap(theme::SPACE_S),
                button(&vm.layout).on_press(ui.send(ReaderEvent::ChangeLayout)),
                text(tr!("Contents")).style(TextStyle::Headline).heading(),
                each(&vm.outline, |o| button(&o.title).on_press(ui.send(ReaderEvent::GoTo(o.page)))),
                hstack![
                    input(&vm.query).placeholder(tr!("Find in the guide")).test_id("query").on_change(ui.send_with(ReaderEvent::QueryChanged)).flex(1.0),
                    button(tr!("Find")).enabled(vm.can_find && !ui.busy()).on_press(ui.send(ReaderEvent::Find)),
                ]
                .gap(theme::SPACE_S)
                .align(Align::Center),
                if vm.has_matches {
                    hstack![
                        text(&vm.matches).flex(1.0),
                        if vm.has_more_matches { button(tr!("Next match")).on_press(ui.send(ReaderEvent::NextMatch)) } else { empty() },
                    ]
                    .align(Align::Center)
                } else {
                    empty()
                },
                hstack![
                    button(tr!("Guide")).on_press(ui.send(ReaderEvent::OpenGuide)).flex(1.0),
                    button(tr!("Locked copy")).on_press(ui.send(ReaderEvent::OpenLocked)).flex(1.0),
                ]
                .gap(theme::SPACE_S),
                if vm.needs_password {
                    hstack![
                        input(&vm.password).secure().placeholder(tr!("Password")).test_id("password").on_change(ui.send_with(ReaderEvent::PasswordChanged)).flex(1.0),
                        button(tr!("Unlock")).on_press(ui.send(ReaderEvent::Unlock)),
                    ]
                    .gap(theme::SPACE_S)
                    .align(Align::Center)
                } else {
                    empty()
                },
                button(tr!("Draw the cover")).enabled(!ui.busy()).on_press(ui.send(ReaderEvent::MakeCover)),
                if vm.has_cover { image(&vm.cover).width(120.0).height(170.0).resize(Resize::Contain) } else { empty() },
            ]
            .gap(theme::SPACE_S)
            .padding(theme::SPACE_M),
        )
        .height(200.0)
        .test_id("controls"),
    ]
}
