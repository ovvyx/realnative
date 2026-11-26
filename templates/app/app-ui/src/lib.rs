//! The app's screens and components. The look lives in `theme/`.
use app_logic::{CounterEvent, CounterVm};
use realnative::prelude::*;

pub mod theme;

#[rn::screen(logic = Counter)]
pub fn counter(vm: &CounterVm, ui: &Ui<CounterEvent>) -> View {
    let details = ui.state(false);
    vstack![
        text(&vm.greeting).style(TextStyle::Title).heading(),
        hstack![
            text(&vm.label).style(TextStyle::Headline).flex(1.0),
            // Icon-only button: a circle, touch area grown around it, corners outside the circle do
            // not react. The label is what VoiceOver/TalkBack read.
            pressable(
                vstack![text("i").style(TextStyle::Headline).color(theme::ON_PRIMARY)]
                    .justify(Justify::Center)
                    .align(Align::Center)
                    .apply(theme::round_icon),
            )
            .hit_shape(HitShape::Circle)
            .hit_slop(theme::HIT_SLOP)
            .accessibility_label(tr!("counter.details"))
            .on_press(details.toggle()),
        ]
        .align(Align::Center),
        hstack![
            button(tr!("counter.increment")).on_press(ui.send(CounterEvent::Increment)).flex(1.0),
            button(tr!("counter.reset"))
                .enabled(vm.can_reset)
                .on_press(ui.send(CounterEvent::Reset))
                .flex(1.0),
        ]
        .gap(theme::SPACE_S),
        if details.get() { note(&vm.details) } else { empty() },
    ]
    .gap(theme::SPACE_L)
    .padding(theme::SPACE_L)
}

/// Reusable UI: written once in Rust, identical on iOS and Android.
#[rn::component]
pub fn note(body: Str) -> View {
    text(body).style(TextStyle::Caption).color(theme::NOTE_TEXT).apply(theme::panel)
}
