use app_logic::*;
use realnative::prelude::*;

pub mod theme;

/// Two tabs, each with its own navigation stack.
#[rn::app]
pub fn app() -> App {
    tabs![
        tab(projects, tr!("tabs.projects")).icon("tab_projects"),
        tab(settings, tr!("tabs.settings")).icon("tab_settings"),
    ]
    // Deep links: tasks://projects/home, https://tasks.example.com/projects/home/tasks/1, ...
    .link("projects/{id}", project_detail)
    .link("projects/{project_id}/tasks/{index}", task)
    .link("settings", settings)
}

#[rn::screen(logic = Projects)]
pub fn projects(vm: &ProjectsVm, ui: &Ui<ProjectsEvent>) -> View {
    ui.title(tr!("My projects")); // a phrase: resolved to its key by `realnative generate`
    // A tap opens the project; a long press shows it in a sheet (a quick look).
    list(&vm.projects, |p| {
        button(&p.label)
            .on_press(ui.push_with(project_detail, &p.id))
            .on_long_press(ui.present_with(project_detail, &p.id))
    })
        .header(
            // A gradient banner, set apart by a margin.
            vstack![text(&vm.summary).style(TextStyle::Headline).color(theme::ON_PRIMARY)]
                .padding(theme::SPACE_L)
                .gradient_horizontal(theme::PRIMARY, theme::ACCENT)
                .corner_radius(theme::RADIUS)
                .margin_v(theme::SPACE_S),
        )
        .empty(text(tr!("projects.empty")))
        .separator(vstack![].height(theme::SPACE_M))
        .content_padding(theme::SPACE_L)
}

#[rn::screen(logic = ProjectDetail)]
pub fn project_detail(vm: &ProjectDetailVm, ui: &Ui<ProjectDetailEvent>) -> View {
    ui.title(&vm.name);
    list(&vm.tasks, |t| {
        hstack![
            vstack![text(&t.title).style(TextStyle::Headline), text(&t.note).apply(theme::label)].flex(1.0),
            button(tr!("project.remove"))
                .accessibility_label(&t.title)
                .on_press(ui.send(ProjectDetailEvent::DeleteTask(t.id.clone()))),
        ]
        .gap(theme::SPACE_S)
        .align(Align::Center)
        .apply(theme::card)
    })
    .separator(vstack![].height(theme::SPACE_S))
    .header(
        vstack![
            asset_image("project_picture")
                .width(96.0)
                .height(96.0)
                .corner_radius(48.0)
                .clip()
                .accessibility_label(tr!("project.picture")),
            text(&vm.count_label).style(TextStyle::Headline),
            button(tr!("project.add")).on_press(ui.present_with(add_task, &vm.id)),
            button(&vm.sort_label).on_press(ui.send(ProjectDetailEvent::ToggleSort)),
            button(tr!("project.open_first"))
                .enabled(vm.has_tasks)
                .on_press(ui.push_with(task, (&vm.id, 0))),
            button(tr!("project.delete")).on_press(ui.confirm_destructive(
                tr!("project.delete_title"),
                tr!("project.delete_message"),
                tr!("project.delete"),
                tr!("common.cancel"),
                ui.send(ProjectDetailEvent::Delete).then(ui.pop()),
            )),
        ]
        .gap(theme::SPACE_M)
        .padding_v(theme::SPACE_S),
    )
    .empty(text(tr!("project.no_tasks")).apply(theme::label))
    .content_padding(theme::SPACE_L)
}

#[rn::screen(logic = TaskView)]
pub fn task(vm: &TaskVm, ui: &Ui<TaskEvent>) -> View {
    ui.title(&vm.position);
    vstack![
        vstack![
            text(&vm.title)
                .style(TextStyle::Title)
                .scale_when(vm.note_shown, 1.08)
                .animation(theme::BOUNCY),
            // Enters and leaves with a transition; the card grows and shrinks smoothly.
            show_if(vm.note_shown, text(&vm.note).style(TextStyle::Headline))
                .transition(Transition::Slide(Edge::Top))
                .animation(theme::QUICK),
        ]
        .gap(theme::SPACE_S)
        .apply(theme::card)
        .animate_size(theme::QUICK)
        // Gestures: a swipe shows the next / previous task; a double tap shows the note.
        .on_swipe(Swipe::Left, ui.send(TaskEvent::Next))
        .on_swipe(Swipe::Right, ui.send(TaskEvent::Previous))
        .on_double_tap(ui.send(TaskEvent::ToggleNote)),
        button(tr!("task.toggle_note")).on_press(ui.send(TaskEvent::ToggleNote)),
        // A scroll view inside a pressable with a control inside (a container): a tap on the scroll
        // view is the outer pressable's.
        pressable(vstack![
            scroll(vstack![text(&vm.position)]).height(88.0),
            pressable(text(&vm.position)).on_press(ui.send(TaskEvent::ToggleNote)),
        ])
            .accessibility_label(tr!("task.note_card"))
            .on_press(ui.send(TaskEvent::ToggleNote)),
        button(tr!("task.next"))
            .enabled(vm.has_next)
            .on_press(ui.push_with(task, (&vm.project_id, vm.next_index))),
        button(tr!("task.to_projects")).on_press(ui.pop_to_root()),
    ]
    .gap(12.0)
    .padding(16.0)
}

#[rn::screen(logic = AddTask)]
pub fn add_task(vm: &AddTaskVm, ui: &Ui<AddTaskEvent>) -> View {
    ui.title(tr!("add.title"));
    // Fields on top, actions at the bottom: the screen shrinks above the keyboard, so the actions
    // stay reachable while typing. A tap beside the fields hides the keyboard.
    vstack![
        scroll(vstack![
            input(&vm.title)
                .placeholder(tr!("add.title_placeholder"))
                .on_change(ui.send_with(AddTaskEvent::TitleChanged))
                .return_key(ReturnKey::Next)
                .auto_focus(),
            input(&vm.note)
                .placeholder(tr!("add.note_placeholder"))
                .on_change(ui.send_with(AddTaskEvent::NoteChanged))
                .return_key(ReturnKey::Done)
                .on_submit(ui.send(AddTaskEvent::Save).then_if(vm.saved, ui.dismiss())),
            text(&vm.message).color(theme::DANGER),
        ]
        .gap(12.0)
        .flex(1.0))
        .flex(1.0),
        button(tr!("add.save"))
            .enabled(vm.can_save)
            .on_press(ui.send(AddTaskEvent::Save).then_if(vm.saved, ui.dismiss())),
        button(tr!("common.cancel")).on_press(ui.dismiss()),
    ]
    .gap(12.0)
    .padding(16.0)
    .flex(1.0)
}

#[rn::screen(logic = Settings)]
pub fn settings(vm: &SettingsVm, ui: &Ui<SettingsEvent>) -> View {
    ui.title(tr!("tabs.settings"));
    ui.alert(vm.show_about, tr!("settings.about"), &vm.about, tr!("common.ok"), ui.send(SettingsEvent::AboutSeen));
    list(&vm.activity, |a| text(&a.label).padding_v(theme::SPACE_M))
        .header(
            vstack![
                image(&vm.logo_url)
                    .resize(Resize::Contain)
                    .width(136.0)
                    .height(46.0)
                    .accessibility_label(tr!("settings.logo")),
                text(&vm.total).style(TextStyle::Headline),
                text(&vm.loaded),
                hstack![
                    button(tr!("settings.check"))
                        .enabled(!ui.busy())
                        .on_press(ui.send(SettingsEvent::CheckConnection))
                        .flex(1.0),
                    text(&vm.connection).flex(1.0),
                ]
                .gap(8.0)
                .align(Align::Center),
                hstack![
                    button(tr!("settings.sign_in")).on_press(ui.send(SettingsEvent::SignIn)).flex(1.0),
                    button(tr!("settings.sign_out")).on_press(ui.send(SettingsEvent::SignOut)).flex(1.0),
                ]
                .gap(8.0),
                // Sign in with Google / Apple (the google_sign_in and apple_sign_in modules).
                hstack![
                    button("Google").enabled(!ui.busy()).on_press(ui.send(SettingsEvent::SignInGoogle)).flex(1.0),
                    button("Apple").enabled(!ui.busy()).on_press(ui.send(SettingsEvent::SignInApple)).flex(1.0),
                ]
                .gap(8.0),
                text(&vm.token),
                hstack![
                    button(tr!("settings.remind")).enabled(!ui.busy()).on_press(ui.send(SettingsEvent::Remind)).flex(1.0),
                    text(&vm.reminder).flex(1.0),
                ]
                .gap(8.0)
                .align(Align::Center),
                button(tr!("settings.remind_weekly")).enabled(!ui.busy()).on_press(ui.send(SettingsEvent::RemindWeekly)),
                // For what color tokens cannot express.
                if ui.dark_mode() { text(tr!("settings.appearance_dark")) } else { text(tr!("settings.appearance_light")) },
                // The app's own color scheme, kept across launches.
                hstack![
                    button(tr!("settings.auto"))
                        .enabled(!ui.color_scheme_is(ColorScheme::System))
                        .on_press(ui.set_color_scheme(ColorScheme::System))
                        .flex(1.0),
                    button(tr!("settings.light"))
                        .enabled(!ui.color_scheme_is(ColorScheme::Light))
                        .on_press(ui.set_color_scheme(ColorScheme::Light))
                        .flex(1.0),
                    button(tr!("settings.dark"))
                        .enabled(!ui.color_scheme_is(ColorScheme::Dark))
                        .on_press(ui.set_color_scheme(ColorScheme::Dark))
                        .flex(1.0),
                ]
                .gap(8.0),
                hstack![
                    button(tr!("Deutsch")).on_press(ui.send(SettingsEvent::German)).flex(1.0),
                    button(tr!("English")).on_press(ui.send(SettingsEvent::English)).flex(1.0),
                    button(tr!("settings.system")).on_press(ui.send(SettingsEvent::SystemLanguage)).flex(1.0),
                ]
                .gap(8.0),
                hstack![
                    button(tr!("settings.about")).on_press(ui.send(SettingsEvent::About)).flex(1.0),
                    button(tr!("settings.website")).on_press(ui.open_url(&vm.website)).flex(1.0),
                ]
                .gap(8.0),
            ]
            .gap(4.0),
        )
        .on_end_reached(ui.send(SettingsEvent::LoadMore))
        .on_refresh(ui.send(SettingsEvent::Refresh))
        .refreshing(vm.refreshing)
        .content_padding(16.0)
}
