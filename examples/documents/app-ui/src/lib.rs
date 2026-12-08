//! One screen: a note to save as a file or share, and the documents with their actions. The look
//! lives in `theme/`.
use app_logic::{DocumentsEvent, DocumentsVm};
use realnative::prelude::*;

pub mod theme;

#[rn::screen(logic = Documents)]
pub fn documents(vm: &DocumentsVm, ui: &Ui<DocumentsEvent>) -> View {
    ui.title(tr!("Documents"));
    ui.on_appear(ui.send(DocumentsEvent::Appeared));
    scroll(
        vstack![
            if vm.has_message { text(&vm.message).apply(theme::panel) } else { empty() },
            text(tr!("Note")).style(TextStyle::Headline).heading(),
            input(&vm.draft).placeholder(tr!("Write a note")).on_change(ui.send_with(DocumentsEvent::DraftChanged)),
            hstack![
                button(tr!("Save as file")).enabled(vm.can_save_note && !ui.busy()).on_press(ui.send(DocumentsEvent::SaveNote)).flex(1.0),
                button(tr!("Share text")).enabled(vm.can_save_note && !ui.busy()).on_press(ui.send(DocumentsEvent::ShareNote)).flex(1.0),
            ]
            .gap(theme::SPACE_S),
            text(tr!("Documents")).style(TextStyle::Headline).heading(),
            button(tr!("Import documents")).enabled(!ui.busy()).on_press(ui.send(DocumentsEvent::Import)),
            if vm.empty { text(tr!("No documents yet.")).color(theme::MUTED) } else { empty() },
            each(&vm.docs, |d| {
                vstack![
                    text(&d.name).style(TextStyle::Headline),
                    text(&d.detail).style(TextStyle::Caption).color(theme::MUTED),
                    hstack![
                        button(tr!("Open")).enabled(!ui.busy()).on_press(ui.send(DocumentsEvent::Open(d.id.clone()))).flex(1.0),
                        button(tr!("Share")).enabled(!ui.busy()).on_press(ui.send(DocumentsEvent::Share(d.id.clone()))).flex(1.0),
                    ]
                    .gap(theme::SPACE_S),
                    hstack![
                        button(tr!("Save a copy")).enabled(!ui.busy()).on_press(ui.send(DocumentsEvent::SaveCopy(d.id.clone()))).flex(1.0),
                        button(tr!("Remove")).enabled(!ui.busy()).on_press(ui.send(DocumentsEvent::Remove(d.id.clone()))).flex(1.0),
                    ]
                    .gap(theme::SPACE_S),
                ]
                .gap(theme::SPACE_S)
                .apply(theme::panel)
            }),
        ]
        .gap(theme::SPACE_M)
        .padding(theme::SPACE_L),
    )
}
