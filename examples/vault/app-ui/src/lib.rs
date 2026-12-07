//! The vault: locked, it shows how the device authenticates and the unlock button; unlocked, the note
//! (written, opened with another prompt, deleted) and the signing key. The look lives in `theme/`.
use app_logic::{VaultEvent, VaultVm};
use realnative::prelude::*;

pub mod theme;

#[rn::screen(logic = Vault)]
pub fn vault(vm: &VaultVm, ui: &Ui<VaultEvent>) -> View {
    ui.title(tr!("Vault"));
    ui.on_appear(ui.send(VaultEvent::Appeared));
    scroll(
        vstack![
            text(&vm.device).color(theme::MUTED),
            if vm.has_message { text(&vm.message).apply(theme::panel) } else { empty() },
            if vm.locked {
                button(&vm.unlock_label).enabled(!ui.busy()).on_press(ui.send(VaultEvent::Unlock))
            } else {
                vstack![
                    text(tr!("Note")).style(TextStyle::Headline).heading(),
                    if vm.has_note {
                        vstack![
                            if vm.note_opened { text(&vm.note).apply(theme::panel) } else { text(tr!("A note is stored. It opens after you authenticate again.")).color(theme::MUTED) },
                            hstack![
                                button(tr!("Open note")).enabled(!ui.busy() && !vm.note_opened).on_press(ui.send(VaultEvent::OpenNote)).flex(1.0),
                                button(tr!("Delete note")).enabled(!ui.busy()).on_press(ui.send(VaultEvent::DeleteNote)).flex(1.0),
                            ]
                            .gap(theme::SPACE_S),
                        ]
                        .gap(theme::SPACE_M)
                    } else {
                        empty()
                    },
                    input(&vm.draft).placeholder(tr!("A secret note")).on_change(ui.send_with(VaultEvent::DraftChanged)),
                    button(tr!("Save note")).enabled(vm.can_save && !ui.busy()).on_press(ui.send(VaultEvent::SaveNote)),
                    text(tr!("Signing key")).style(TextStyle::Headline).heading(),
                    if vm.has_key {
                        vstack![
                            text(&vm.key).color(theme::MUTED),
                            hstack![
                                button(tr!("Sign in")).enabled(!ui.busy()).on_press(ui.send(VaultEvent::Sign)).flex(1.0),
                                button(tr!("Delete key")).enabled(!ui.busy()).on_press(ui.send(VaultEvent::DeleteKey)).flex(1.0),
                            ]
                            .gap(theme::SPACE_S),
                        ]
                        .gap(theme::SPACE_M)
                    } else {
                        button(tr!("Create key")).enabled(!ui.busy()).on_press(ui.send(VaultEvent::CreateKey))
                    },
                    button(tr!("Lock")).on_press(ui.send(VaultEvent::Lock)),
                ]
                .gap(theme::SPACE_M)
            },
        ]
        .gap(theme::SPACE_L)
        .padding(theme::SPACE_L),
    )
}
