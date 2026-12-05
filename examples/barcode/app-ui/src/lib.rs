//! The app's screens: the scanner (camera, a code's card), the history of scans and one code.
//! The look lives in `theme/`.
use app_logic::{CodeEvent, CodeVm, HistoryEvent, HistoryVm, ScannerEvent, ScannerVm};
use barcode_scanner::barcode_camera;
use realnative::prelude::*;

pub mod theme;

#[rn::app]
pub fn app() -> App {
    tabs![tab(scanner, tr!("tabs.scan")).icon("tab_scan"), tab(history, tr!("tabs.history")).icon("tab_history")]
}

/// The camera fills the screen; a code it reads shows on a card at the bottom, with what can be
/// done with it. A photo from the library can be scanned too.
#[rn::screen(logic = Scanner)]
pub fn scanner(vm: &ScannerVm, ui: &Ui<ScannerEvent>) -> View {
    ui.on_appear(ui.send(ScannerEvent::Appeared));
    vstack![zstack![
        barcode_camera(vm.camera, vm.torch).absolute_fill(),
        vstack![
            if vm.camera_denied {
                text(tr!("scan.camera_denied")).color(theme::OVER_CAMERA).apply(theme::camera_pill)
            } else if !vm.has_code {
                text(tr!("scan.hint")).color(theme::OVER_CAMERA).apply(theme::camera_pill)
            } else {
                empty()
            },
            vstack![].flex(1.0),
            if vm.has_code {
                vstack![
                    hstack![
                        text(&vm.code.kind).style(TextStyle::Headline).color(theme::PRIMARY),
                        text(&vm.code.format).style(TextStyle::Caption).color(theme::MUTED),
                        vstack![].flex(1.0),
                        pressable(text("✕").style(TextStyle::Headline).color(theme::MUTED))
                            .accessibility_label(tr!("scan.close"))
                            .hit_slop(12.0)
                            .on_press(ui.send(ScannerEvent::Dismiss)),
                    ]
                    .gap(theme::SPACE_S)
                    .align(Align::Center),
                    text(&vm.code.title).color(theme::CARD_TEXT).max_lines(4).test_id("code-title"),
                    if vm.code.has_detail {
                        text(&vm.code.detail).style(TextStyle::Caption).color(theme::MUTED).max_lines(6)
                    } else {
                        empty()
                    },
                    if vm.has_status { text(&vm.status).style(TextStyle::Caption).color(theme::MUTED) } else { empty() },
                    hstack![
                        if vm.code.has_action {
                            button(&vm.code.action).on_press(ui.open_url(&vm.code.action_url)).flex(1.0)
                        } else {
                            empty()
                        },
                        button(&vm.code.copy_label).on_press(ui.send(ScannerEvent::Copy)).flex(1.0),
                    ]
                    .gap(theme::SPACE_S),
                ]
                .gap(theme::SPACE_S)
                .apply(theme::code_card)
            } else if vm.has_status {
                text(&vm.status).color(theme::OVER_CAMERA).apply(theme::camera_pill)
            } else {
                empty()
            },
            hstack![
                button(tr!("scan.photo")).enabled(!ui.busy()).on_press(ui.send(ScannerEvent::PickPhoto)).flex(1.0),
                if vm.camera {
                    button(&vm.torch_label)
                        .on_press(ui.send(ScannerEvent::ToggleTorch))
                        .flex(1.0)
                } else {
                    empty()
                },
            ]
            .gap(theme::SPACE_S),
        ]
        .gap(theme::SPACE_M)
        .padding(theme::SPACE_L)
        .absolute_fill(),
    ]
    .flex(1.0)]
    .background(theme::SCRIM)
}

/// Every code scanned, newest first; a row opens the code.
#[rn::screen(logic = History)]
pub fn history(vm: &HistoryVm, ui: &Ui<HistoryEvent>) -> View {
    ui.title(tr!("history.title"));
    list(&vm.rows, |row| {
        pressable(
            vstack![
                text(&row.title).color(theme::CARD_TEXT).max_lines(2),
                text(&row.subtitle).style(TextStyle::Caption).color(theme::MUTED),
            ]
            .gap(theme::SPACE_XS)
            .apply(theme::history_row),
        )
        .on_press(ui.push_with(code, &row.id))
    })
    .header(if vm.empty {
        empty()
    } else {
        hstack![
            text(&vm.summary).style(TextStyle::Caption).color(theme::MUTED).flex(1.0),
            button(tr!("history.clear")).on_press(ui.confirm_destructive(
                tr!("history.clear_title"),
                tr!("history.clear_message"),
                tr!("history.clear"),
                tr!("history.cancel"),
                ui.send(HistoryEvent::Clear),
            )),
        ]
        .align(Align::Center)
    })
    .empty(text(tr!("history.empty")).color(theme::MUTED).padding(theme::SPACE_L))
    .separator(vstack![].height(theme::SPACE_S))
    .content_padding(theme::SPACE_L)
}

/// One code from the history: all it holds and what can be done with it.
#[rn::screen(logic = Code)]
pub fn code(vm: &CodeVm, ui: &Ui<CodeEvent>) -> View {
    ui.title(&vm.kind);
    scroll(
        vstack![
            text(&vm.format).style(TextStyle::Caption).color(theme::MUTED),
            text(&vm.title).style(TextStyle::Headline).color(theme::CARD_TEXT),
            if vm.has_detail { text(&vm.detail).color(theme::CARD_TEXT) } else { empty() },
            text(&vm.when).style(TextStyle::Caption).color(theme::MUTED),
            if vm.has_action { button(&vm.action).on_press(ui.open_url(&vm.action_url)) } else { empty() },
            button(&vm.copy_label).on_press(ui.send(CodeEvent::Copy)),
            button(tr!("code.delete")).on_press(ui.send(CodeEvent::Delete).then(ui.pop())),
        ]
        .gap(theme::SPACE_M)
        .padding(theme::SPACE_L),
    )
}
