use app_logic::{CounterEvent, CounterVm};
use realnative::prelude::*;

#[rn::screen(logic = Counter)]
pub fn counter(vm: &CounterVm, ui: &Ui<CounterEvent>) -> View {
    let details = ui.state(false);
    vstack![
        text(&vm.greeting).style(TextStyle::Title).heading(),
        hstack![
            text(&vm.label).style(TextStyle::Headline).flex(1.0),
            // Icon-only button: a circle, touch area grown to 48 × 48 and by 8 more around it,
            // corners outside the circle do not react. The label is what VoiceOver/TalkBack read.
            pressable(
                vstack![text("i").style(TextStyle::Headline).color(rgb(0xFFFFFF))]
                    .justify(Justify::Center)
                    .align(Align::Center)
                    .width(32.0)
                    .height(32.0)
                    .background(rgb(0x2563EB))
                    .corner_radius(16.0),
            )
            .hit_shape(HitShape::Circle)
            .hit_slop(8.0)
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
        .gap(8.0),
        if details.get() { note(&vm.details) } else { empty() },
    ]
    .gap(16.0)
    .padding(16.0)
}

/// Reusable UI: written once in Rust, identical on iOS and Android.
#[rn::component]
pub fn note(body: Str) -> View {
    text(body)
        .style(TextStyle::Caption)
        .color(rgb(0x374151))
        .padding(12.0)
        .background(rgb(0xF3F4F6))
        .corner_radius(8.0)
}
