use app_logic::{ScanEvent, ScanVm};
use realnative::prelude::*;

#[rn::screen(logic = Scan)]
pub fn scan(vm: &ScanVm, ui: &Ui<ScanEvent>) -> View {
    vstack![
        text(tr!("scan.title")).style(TextStyle::Title).heading(),
        text(tr!("scan.hint")).color(rgb(0x6B7280)),
        button(tr!("scan.pick"))
            .enabled(!ui.busy())
            .on_press(ui.send(ScanEvent::PickPhoto)),
        if ui.busy() { text(tr!("scan.working")) } else { empty() },
        if vm.has_status { result_card(&vm.status, &vm.words, vm.has_words) } else { empty() },
        button(tr!("scan.clear"))
            .enabled(vm.has_status && !ui.busy())
            .on_press(ui.send(ScanEvent::Clear)),
    ]
    .gap(16.0)
    .padding(16.0)
}

/// The result of a scan: status line and, if any, the words.
#[rn::component]
pub fn result_card(status: Str, words: Str, has_words: bool) -> View {
    vstack![
        text(status).style(TextStyle::Headline),
        if has_words { text(words) } else { empty() },
    ]
    .gap(8.0)
    .padding(16.0)
    .background(rgb(0xEEF2FF))
    .corner_radius(12.0)
}
