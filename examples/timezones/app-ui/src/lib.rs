//! One screen: the meeting in five cities, formatted in the app's language and by the system
//! settings, with buttons to move it and to switch the language. The look lives in `theme/`.
use app_logic::{MeetingEvent, MeetingVm};
use realnative::prelude::*;

pub mod theme;

#[rn::screen(logic = MeetingLogic)]
pub fn meeting(vm: &MeetingVm, ui: &Ui<MeetingEvent>) -> View {
    ui.title(tr!("Time zones"));
    ui.on_appear(ui.send(MeetingEvent::Refresh));
    scroll(
        vstack![
            hstack![
                button("English").on_press(ui.send(MeetingEvent::English)).flex(1.0),
                button("Deutsch").on_press(ui.send(MeetingEvent::German)).flex(1.0),
                button("Русский").on_press(ui.send(MeetingEvent::Russian)).flex(1.0),
            ]
            .gap(theme::SPACE_S),
            text(&vm.now).color(theme::MUTED),
            text(tr!("Meeting")).style(TextStyle::Headline).heading(),
            text(&vm.meeting),
            text(&vm.countdown).color(theme::MUTED),
            hstack![
                button(tr!("1 hour earlier")).on_press(ui.send(MeetingEvent::Earlier)).flex(1.0),
                button(tr!("1 hour later")).on_press(ui.send(MeetingEvent::Later)).flex(1.0),
            ]
            .gap(theme::SPACE_S),
            each(&vm.cities, |c| {
                vstack![
                    text(&c.name).style(TextStyle::Headline),
                    text(&c.time),
                    text(&c.detail).style(TextStyle::Caption).color(theme::MUTED),
                ]
                .gap(theme::SPACE_XS)
                .apply(theme::panel)
            }),
            text(&vm.distance),
            text(tr!("System formats")).style(TextStyle::Headline).heading(),
            vstack![
                text(&vm.system_meeting),
                text(&vm.system_countdown),
                text(&vm.system_distance),
                text(&vm.system_settings).style(TextStyle::Caption).color(theme::MUTED),
            ]
            .gap(theme::SPACE_XS)
            .apply(theme::panel),
        ]
        .gap(theme::SPACE_M)
        .padding(theme::SPACE_L),
    )
}
