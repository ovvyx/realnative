//! The app's screens: the map with the saved places, and their list. The look lives in `theme/`.
use app_logic::{ExploreEvent, ExploreVm, SavedEvent, SavedVm};
use maps::map_view;
use realnative::prelude::*;

pub mod theme;

#[rn::app]
pub fn app() -> App {
    tabs![tab(explore, tr!("tabs.map")).icon("tab_map"), tab(saved, tr!("tabs.places")).icon("tab_places")]
}

/// The map fills the screen; a place's card at the bottom; "My location" asks for the position only
/// when tapped.
#[rn::screen(logic = Explore)]
pub fn explore(vm: &ExploreVm, ui: &Ui<ExploreEvent>) -> View {
    ui.on_appear(ui.send(ExploreEvent::Appeared));
    vstack![zstack![
        map_view("main", &vm.provider, vm.shows_me).absolute_fill(),
        vstack![
            if vm.has_status {
                text(&vm.status).color(theme::ON_PILL).apply(theme::pill)
            } else if vm.has_hint {
                text(&vm.hint).color(theme::ON_PILL).apply(theme::pill)
            } else {
                empty()
            },
            vstack![].flex(1.0),
            if vm.has_selected {
                vstack![
                    hstack![
                        text(&vm.selected_name).style(TextStyle::Headline).color(theme::CARD_TEXT).max_lines(2).flex(1.0),
                        pressable(text("✕").style(TextStyle::Headline).color(theme::MUTED))
                            .accessibility_label(tr!("place.close"))
                            .hit_slop(12.0)
                            .on_press(ui.send(ExploreEvent::CloseCard)),
                    ]
                    .gap(theme::SPACE_S),
                    text(&vm.selected_address).color(theme::MUTED).max_lines(2),
                    if vm.has_distance { text(&vm.selected_distance).style(TextStyle::Caption).color(theme::MUTED) } else { empty() },
                    button(tr!("place.remove")).on_press(ui.send(ExploreEvent::RemoveSelected)),
                ]
                .gap(theme::SPACE_S)
                .apply(theme::card)
            } else {
                empty()
            },
            hstack![
                button(&vm.next_map_type).on_press(ui.send(ExploreEvent::NextMapType)),
                vstack![].flex(1.0),
                button(tr!("map.my_location")).enabled(!ui.busy()).on_press(ui.send(ExploreEvent::LocateMe)),
            ],
        ]
        .gap(theme::SPACE_M)
        .padding(theme::SPACE_L)
        .absolute_fill(),
    ]
    .flex(1.0)]
}

/// The saved places, nearest first once the position is known; a row shows the place on the map.
#[rn::screen(logic = Saved)]
pub fn saved(vm: &SavedVm, ui: &Ui<SavedEvent>) -> View {
    ui.title(tr!("places.title"));
    list(&vm.rows, |row| {
        pressable(
            vstack![
                text(&row.name).color(theme::CARD_TEXT).max_lines(2),
                text(&row.detail).style(TextStyle::Caption).color(theme::MUTED).max_lines(2),
            ]
            .gap(theme::SPACE_XS)
            .apply(theme::row),
        )
        .on_press(ui.send(SavedEvent::Show(row.id.clone())).then(ui.select_tab(explore)))
    })
    .empty(text(tr!("places.empty")).color(theme::MUTED).padding(theme::SPACE_L))
    .separator(vstack![].height(theme::SPACE_S))
    .content_padding(theme::SPACE_L)
}
