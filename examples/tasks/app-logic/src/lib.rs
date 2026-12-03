//! App logic of the tasks example: projects with tasks, shared by every screen and kept in SQLite.
//! All state, decisions and formatting live here; screens only display view models and navigate.
use std::sync::{LazyLock, Mutex};

uniffi::setup_scaffolding!();
// Localization (Locon): locales/*.json embedded; the UI reads its strings from here.
realnative_l10n::setup!(source = "en");
// `notify_ui` and the query cache: the UI hears about data that arrives without an event.
realnative_logic::setup!();
use locon::t;

struct Task {
    title: String,
    note: String,
}

struct Project {
    id: String,
    name: String,
    tasks: Vec<Task>,
}

const MIGRATIONS: [&str; 1] = ["
    CREATE TABLE project (id TEXT PRIMARY KEY, name TEXT NOT NULL, pos INTEGER NOT NULL);
    CREATE TABLE task (
        project_id TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
        pos INTEGER NOT NULL, title TEXT NOT NULL, note TEXT NOT NULL,
        PRIMARY KEY (project_id, title)
    );"];

/// SQLite in the app's data directory; `None` where no platform is installed (unit tests).
/// Connectivity (a page Apple serves for checks), cached for 30 s and shared by screens.
static CONNECTION: realnative_logic::Query<String> = realnative_logic::Query::new(std::time::Duration::from_secs(30));
const CONNECTION_KEY: &str = "apple";

async fn check_connection() -> Result<String, String> {
    let api = http::Api::new("https://www.apple.com/library/test");
    match api.request("GET", "success.html", None).await {
        Ok(r) if r.text().contains("Success") => Ok(t!("Online")),
        Ok(r) => Ok(format!("HTTP {}", r.status)),
        Err(e) => Err(e.to_string()),
    }
}

static DB: LazyLock<Option<Mutex<storage::rusqlite::Connection>>> = LazyLock::new(|| {
    let db = storage::open_db("tasks.db", &MIGRATIONS).ok()?;
    // UI tests start from the seed data (`TASKS_RESET` in the launch environment).
    if std::env::var_os("TASKS_RESET").is_some() {
        db.execute_batch("DELETE FROM task; DELETE FROM project;").ok()?;
        if let Ok(kv) = storage::kv() {
            kv.clear().ok()?;
        }
    }
    Some(Mutex::new(db))
});

/// Preferences in the key-value store.
const SORT_BY_TITLE: &str = "sort_by_title";

fn sort_by_title() -> bool {
    LazyLock::force(&DB); // applies `TASKS_RESET` first
    storage::kv().ok().and_then(|kv| kv.get(SORT_BY_TITLE)).unwrap_or(false)
}

fn load() -> Option<Vec<Project>> {
    let db = DB.as_ref()?.lock().unwrap();
    let mut projects: Vec<Project> = db
        .prepare("SELECT id, name FROM project ORDER BY pos")
        .ok()?
        .query_map([], |r| Ok(Project { id: r.get(0)?, name: r.get(1)?, tasks: vec![] }))
        .ok()?
        .collect::<Result<_, _>>()
        .ok()?;
    let mut q = db.prepare("SELECT title, note FROM task WHERE project_id = ?1 ORDER BY pos").ok()?;
    for p in &mut projects {
        p.tasks = q
            .query_map([&p.id], |r| Ok(Task { title: r.get(0)?, note: r.get(1)? }))
            .ok()?
            .collect::<Result<_, _>>()
            .ok()?;
    }
    (!projects.is_empty()).then_some(projects)
}

/// Writes the whole store (a few rows) in one transaction after every change.
fn save(projects: &[Project]) {
    let Some(db) = DB.as_ref() else { return };
    let mut db = db.lock().unwrap();
    let Ok(tx) = db.transaction() else { return };
    let ok = (|| -> storage::rusqlite::Result<()> {
        tx.execute_batch("DELETE FROM task; DELETE FROM project;")?;
        for (i, p) in projects.iter().enumerate() {
            tx.execute("INSERT INTO project VALUES (?1, ?2, ?3)", (&p.id, &p.name, i as i64))?;
            for (j, task) in p.tasks.iter().enumerate() {
                tx.execute("INSERT INTO task VALUES (?1, ?2, ?3, ?4)", (&p.id, j as i64, &task.title, &task.note))?;
            }
        }
        Ok(())
    })();
    if ok.is_ok() {
        let _ = tx.commit();
    }
}

/// One store for the whole app: every screen's logic object reads and changes it. Loaded from
/// SQLite (seed data on first launch), saved after every change.
static STORE: LazyLock<Mutex<Vec<Project>>> = LazyLock::new(|| {
    if let Some(projects) = load() {
        return Mutex::new(projects);
    }
    let task = |t: &str, n: &str| Task { title: t.into(), note: n.into() };
    let seed = Mutex::new(vec![
        Project {
            id: "home".into(),
            name: "Home".into(),
            tasks: vec![task("Buy milk", "2 liters"), task("Water plants", "balcony")],
        },
        Project { id: "work".into(), name: "Work".into(), tasks: vec![task("Prepare slides", "for Monday")] },
    ]);
    save(&seed.lock().unwrap());
    seed
});

fn with_project<T>(id: &str, f: impl FnOnce(&mut Project) -> T) -> Option<T> {
    STORE.lock().unwrap().iter_mut().find(|p| p.id == id).map(f)
}

/// Changes one project and saves the store.
fn change_project<T>(id: &str, f: impl FnOnce(&mut Project) -> T) -> Option<T> {
    let mut store = STORE.lock().unwrap();
    let r = store.iter_mut().find(|p| p.id == id).map(f);
    save(&store);
    r
}

fn tasks_label(n: usize) -> String {
    t!("{count} tasks", count = n)
}

// ---- Projects (tab 1) ----

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ProjectRow {
    pub id: String,
    pub label: String,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ProjectsVm {
    pub projects: Vec<ProjectRow>,
    pub summary: String,
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum ProjectsEvent {
    Reset,
}

#[derive(uniffi::Object, Default)]
pub struct Projects;

#[uniffi::export]
impl Projects {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self
    }

    pub fn view(&self) -> ProjectsVm {
        let store = STORE.lock().unwrap();
        ProjectsVm {
            projects: store
                .iter()
                .map(|p| ProjectRow { id: p.id.clone(), label: format!("{} · {}", p.name, tasks_label(p.tasks.len())) })
                .collect(),
            summary: t!("{count} projects", count = store.len()),
        }
    }

    pub fn handle(&self, event: ProjectsEvent) -> ProjectsVm {
        match event {
            ProjectsEvent::Reset => {}
        }
        self.view()
    }
}

// ---- Project detail (pushed with the project id) ----

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct TaskRow {
    pub id: String,
    pub title: String,
    pub note: String,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ProjectDetailVm {
    pub id: String,
    pub name: String,
    pub count_label: String,
    pub has_tasks: bool,
    pub tasks: Vec<TaskRow>,
    pub sort_label: String,
}

#[derive(uniffi::Enum, Clone, Debug)]
pub enum ProjectDetailEvent {
    Delete,
    /// Sorts by title or by when added; remembered across launches.
    ToggleSort,
    /// Removes the task with this id (the row key).
    DeleteTask(String),
}

#[derive(uniffi::Object)]
pub struct ProjectDetail {
    id: String,
}

#[uniffi::export]
impl ProjectDetail {
    #[uniffi::constructor]
    pub fn new(id: String) -> Self {
        Self { id }
    }

    pub fn view(&self) -> ProjectDetailVm {
        let by_title = sort_by_title();
        let sort_label = if by_title { t!("Sort: A–Z") } else { t!("Sort: added") };
        with_project(&self.id, |p| {
            let mut tasks: Vec<TaskRow> = p
                .tasks
                .iter()
                .map(|t| TaskRow { id: t.title.clone(), title: t.title.clone(), note: t.note.clone() })
                .collect();
            if by_title {
                tasks.sort_by_key(|t| t.title.to_lowercase());
            }
            ProjectDetailVm {
                id: p.id.clone(),
                name: p.name.clone(),
                count_label: tasks_label(p.tasks.len()),
                has_tasks: !p.tasks.is_empty(),
                tasks,
                sort_label: sort_label.clone(),
            }
        })
        .unwrap_or(ProjectDetailVm {
            id: self.id.clone(),
            name: String::new(),
            count_label: String::new(),
            has_tasks: false,
            tasks: vec![],
            sort_label: String::new(),
        })
    }

    pub fn handle(&self, event: ProjectDetailEvent) -> ProjectDetailVm {
        match event {
            ProjectDetailEvent::Delete => {
                let mut store = STORE.lock().unwrap();
                store.retain(|p| p.id != self.id);
                save(&store);
            }
            ProjectDetailEvent::ToggleSort => {
                if let Ok(kv) = storage::kv() {
                    let _ = kv.set(SORT_BY_TITLE, &!sort_by_title());
                }
            }
            ProjectDetailEvent::DeleteTask(title) => {
                change_project(&self.id, |p| p.tasks.retain(|t| t.title != title));
            }
        }
        self.view()
    }
}

// ---- Task (pushed with project id and index: two route parameters) ----

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct TaskVm {
    pub project_id: String,
    pub title: String,
    pub note: String,
    /// The note is shown (animated in and out by the UI).
    pub note_shown: bool,
    pub position: String,
    pub has_next: bool,
    pub next_index: i64,
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum TaskEvent {
    ToggleNote,
    /// Swiped away to the left: the next task of the project, on the same screen.
    Next,
    /// Swiped away to the right: the previous task.
    Previous,
}

#[derive(uniffi::Object)]
pub struct TaskView {
    project_id: String,
    /// Starts at the route parameter; swipes move it.
    index: Mutex<i64>,
    note_shown: Mutex<bool>,
}

#[uniffi::export]
impl TaskView {
    #[uniffi::constructor]
    pub fn new(project_id: String, index: i64) -> Self {
        Self { project_id, index: Mutex::new(index), note_shown: Mutex::new(false) }
    }

    pub fn view(&self) -> TaskVm {
        let shown = *self.note_shown.lock().unwrap();
        let index = *self.index.lock().unwrap();
        with_project(&self.project_id, |p| {
            let n = p.tasks.len();
            p.tasks.get(index as usize).map(|task| TaskVm {
                project_id: self.project_id.clone(),
                has_next: (index as usize) + 1 < n,
                next_index: index + 1,
                title: task.title.clone(),
                note: task.note.clone(),
                note_shown: shown,
                position: t!("Task {n} of {total}", n = index + 1, total = n),
            })
        })
        .flatten()
        .unwrap_or(TaskVm {
            project_id: self.project_id.clone(),
            has_next: false,
            next_index: 0,
            title: String::new(),
            note: String::new(),
            note_shown: false,
            position: String::new(),
        })
    }

    pub fn handle(&self, event: TaskEvent) -> TaskVm {
        match event {
            TaskEvent::ToggleNote => {
                let mut s = self.note_shown.lock().unwrap();
                *s = !*s;
            }
            TaskEvent::Next | TaskEvent::Previous => {
                let n = with_project(&self.project_id, |p| p.tasks.len() as i64).unwrap_or(0);
                let mut i = self.index.lock().unwrap();
                let step = if matches!(event, TaskEvent::Next) { 1 } else { -1 };
                // Around the project: after the last task comes the first.
                if n > 0 {
                    *i = (*i + step).rem_euclid(n);
                }
                *self.note_shown.lock().unwrap() = false;
            }
        }
        self.view()
    }
}

// ---- Add task (presented in a sheet; text fields) ----

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct AddTaskVm {
    pub title: String,
    pub note: String,
    pub can_save: bool,
    pub saved: bool,
    pub message: String,
}

#[derive(uniffi::Enum, Clone, Debug)]
pub enum AddTaskEvent {
    TitleChanged(String),
    NoteChanged(String),
    /// Adds the task; a title the project already has is rejected and the sheet stays open.
    Save,
}

#[derive(uniffi::Object)]
pub struct AddTask {
    project_id: String,
    state: Mutex<AddTaskVm>,
}

#[uniffi::export]
impl AddTask {
    #[uniffi::constructor]
    pub fn new(project_id: String) -> Self {
        Self {
            project_id,
            state: Mutex::new(AddTaskVm {
                title: String::new(),
                note: String::new(),
                can_save: false,
                saved: false,
                message: String::new(),
            }),
        }
    }

    pub fn view(&self) -> AddTaskVm {
        self.state.lock().unwrap().clone()
    }

    pub fn handle(&self, event: AddTaskEvent) -> AddTaskVm {
        let mut st = self.state.lock().unwrap();
        st.saved = false;
        match event {
            AddTaskEvent::TitleChanged(v) => {
                st.title = v;
                st.message.clear();
            }
            AddTaskEvent::NoteChanged(v) => st.note = v,
            AddTaskEvent::Save => {
                let (title, note) = (st.title.trim().to_string(), st.note.trim().to_string());
                let result = change_project(&self.project_id, |p| {
                    if p.tasks.iter().any(|t| t.title == title) {
                        Err(t!("“{title}” is already in the project", title = title))
                    } else {
                        p.tasks.push(Task { title: title.clone(), note: note.clone() });
                        Ok(())
                    }
                })
                .unwrap_or(Err(String::new()));
                match result {
                    Ok(()) => {
                        st.saved = true;
                        st.title.clear();
                        st.note.clear();
                        st.message.clear();
                    }
                    Err(m) => st.message = m,
                }
            }
        }
        st.can_save = !st.title.trim().is_empty();
        st.clone()
    }
}

// ---- Settings (tab 2) ----

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ActivityRow {
    pub id: i64,
    pub label: String,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct SettingsVm {
    /// A remote image (cached natively).
    pub logo_url: String,
    pub total: String,
    pub activity: Vec<ActivityRow>,
    pub loaded: String,
    pub refreshing: bool,
    pub show_about: bool,
    pub about: String,
    pub website: String,
    /// Result of the last connection check (HTTP through the native stack).
    pub connection: String,
    /// What happened to the last reminder request.
    pub reminder: String,
    /// Whether a session token is in secure storage (Keychain / Keystore).
    pub token: String,
    /// The app's current language (switchable in the app, instantly).
    pub language: String,
}

#[derive(uniffi::Enum, Clone, Copy, Debug)]
pub enum SettingsEvent {
    /// Next page of the activity list (infinite list).
    LoadMore,
    /// Pull to refresh: back to the first page.
    Refresh,
    About,
    AboutSeen,
    CheckConnection,
    /// Stores a demo session token in secure storage.
    SignIn,
    /// Sign in with Google / Apple; the ID token goes to secure storage (a real app sends it to its
    /// server, which verifies it and starts a session).
    SignInGoogle,
    SignInApple,
    SignOut,
    German,
    English,
    /// Follow the device's languages again.
    SystemLanguage,
    /// A local notification in 3 s; tapping it opens the Work project (a deep link).
    Remind,
    /// A notification every Monday at 09:00, then read back from the scheduled ones.
    RemindWeekly,
}

const PAGE: i64 = 30;
const ACTIVITY: i64 = 90;
const TOKEN: &str = "session_token";
// OAuth client IDs from the Google Cloud console ("Web application" and "iOS"). Empty here: the
// Google button says what is missing. The reversed iOS client ID goes to `[links] schemes`.
const GOOGLE_SERVER_CLIENT_ID: &str = "";
const GOOGLE_IOS_CLIENT_ID: &str = "";

#[derive(uniffi::Object)]
pub struct Settings {
    pages: Mutex<i64>,
    about: Mutex<bool>,
    reminder: Mutex<String>,
    account: Mutex<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pages: Mutex::new(1),
            about: Mutex::new(false),
            reminder: Mutex::new(String::new()),
            account: Mutex::new(String::new()),
        }
    }
}

#[uniffi::export]
impl Settings {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn view(&self) -> SettingsVm {
        let n: usize = STORE.lock().unwrap().iter().map(|p| p.tasks.len()).sum();
        let shown = (*self.pages.lock().unwrap() * PAGE).min(ACTIVITY);
        SettingsVm {
            logo_url: "https://www.google.com/images/branding/googlelogo/2x/googlelogo_color_272x92dp.png".into(),
            total: t!("Total: {tasks}", tasks = tasks_label(n)),
            activity: (1..=shown).map(|i| ActivityRow { id: i, label: t!("Activity {n}", n = i) }).collect(),
            loaded: t!("Loaded {n}", n = shown),
            refreshing: false,
            show_about: *self.about.lock().unwrap(),
            about: format!("Tasks {}", env!("CARGO_PKG_VERSION")),
            website: "https://www.apple.com".into(),
            // Cached query (stale-while-revalidate): fetched in the background when the tab is first shown or
            // the value is older than 30 s; the screen updates when it arrives, without an event.
            connection: {
                let q = CONNECTION.get(CONNECTION_KEY, check_connection);
                match (q.data, q.error) {
                    (Some(d), _) => d,
                    (None, Some(e)) => e,
                    (None, None) if q.loading => t!("Checking…"),
                    (None, None) => t!("Not checked"),
                }
            },
            reminder: self.reminder.lock().unwrap().clone(),
            token: {
                let token = match storage::secure_storage().map(|s| s.get(TOKEN.into())) {
                    Some(Ok(Some(_))) => t!("Token: saved"),
                    Some(Ok(None)) | None => t!("Token: none"),
                    Some(Err(e)) => format!("Token: {e}"),
                };
                let account = self.account.lock().unwrap().clone();
                if account.is_empty() { token } else { format!("{token} · {account}") }
            },
            language: locon::locale().unwrap_or_default(),
        }
    }

    pub async fn handle(&self, event: SettingsEvent) -> SettingsVm {
        if let SettingsEvent::Remind = event {
            let status = match notifications::notifications() {
                None => t!("Notifications are off"),
                Some(n) => match n.request_permission(Default::default()).await {
                    Ok(notifications::PermissionStatus::Granted | notifications::PermissionStatus::Provisional) => {
                        let mut reminder = notifications::Notification::new(
                            "work",
                            t!("Tasks"),
                            t!("Prepare slides for Monday"),
                            notifications::Trigger::After { seconds: 3.0, repeats: false },
                        );
                        reminder.link = Some("tasks://projects/work".into());
                        let r = n.schedule(reminder).await;
                        if r.is_ok() { t!("Reminder in 3 s") } else { t!("Notifications are off") }
                    }
                    _ => t!("Notifications are off"),
                },
            };
            *self.reminder.lock().unwrap() = status;
            return self.view();
        }
        if let SettingsEvent::RemindWeekly = event {
            let status = match notifications::notifications() {
                None => t!("Notifications are off"),
                Some(n) => weekly_reminder(n.as_ref()).await.unwrap_or_else(|| t!("Notifications are off")),
            };
            *self.reminder.lock().unwrap() = status;
            return self.view();
        }
        if let SettingsEvent::SignOut = event {
            // Forget the Google account on the device too (the next sign-in shows the picker).
            if let Some(g) = google_sign_in::google_sign_in() {
                let _ = g.sign_out().await;
            }
        }
        if let SettingsEvent::SignInGoogle | SettingsEvent::SignInApple = event {
            let status = sign_in(matches!(event, SettingsEvent::SignInGoogle)).await;
            *self.account.lock().unwrap() = status;
            return self.view();
        }
        if let SettingsEvent::CheckConnection = event {
            // Fetches now and waits (the button is disabled meanwhile); shares the cache with `view`.
            CONNECTION.refetch(CONNECTION_KEY, check_connection()).await;
            return self.view();
        }
        let mut p = self.pages.lock().unwrap();
        match event {
            SettingsEvent::LoadMore => *p = (*p + 1).min(ACTIVITY / PAGE),
            SettingsEvent::Refresh => *p = 1,
            SettingsEvent::About => *self.about.lock().unwrap() = true,
            SettingsEvent::AboutSeen => *self.about.lock().unwrap() = false,
            SettingsEvent::CheckConnection
            | SettingsEvent::Remind
            | SettingsEvent::RemindWeekly
            | SettingsEvent::SignInGoogle
            | SettingsEvent::SignInApple => {}
            SettingsEvent::German => realnative_l10n::set_language(Some("de")),
            SettingsEvent::English => realnative_l10n::set_language(Some("en")),
            SettingsEvent::SystemLanguage => realnative_l10n::set_language(None),
            SettingsEvent::SignIn => {
                if let Some(s) = storage::secure_storage() {
                    let _ = s.set(TOKEN.into(), "demo-token".into());
                }
            }
            SettingsEvent::SignOut => {
                if let Some(s) = storage::secure_storage() {
                    let _ = s.delete(TOKEN.into());
                }
                self.account.lock().unwrap().clear();
            }
        }
        drop(p);
        self.view()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // One test: the store is shared by the whole process.
    #[test]
    fn screens_share_the_store() {
        assert_eq!(Projects::new().view().projects[0].label, "Home · 2 tasks");
        let add = AddTask::new("home".into());
        assert!(add.handle(AddTaskEvent::TitleChanged("Buy milk".into())).can_save);
        assert!(!add.handle(AddTaskEvent::Save).saved);
        add.handle(AddTaskEvent::TitleChanged("Call Anna".into()));
        add.handle(AddTaskEvent::NoteChanged("about the trip".into()));
        let vm = add.handle(AddTaskEvent::Save);
        assert!(vm.saved && vm.title.is_empty());
        assert_eq!(ProjectDetail::new("home".into()).view().count_label, "3 tasks");
        let task = TaskView::new("home".into(), 2);
        assert!(!task.view().note_shown);
        let vm = task.handle(TaskEvent::ToggleNote);
        assert!(vm.note_shown && vm.note == "about the trip");
        let detail = ProjectDetail::new("home".into());
        assert_eq!(detail.handle(ProjectDetailEvent::DeleteTask("Call Anna".into())).tasks.len(), 2);
        ProjectDetail::new("work".into()).handle(ProjectDetailEvent::Delete);
        assert_eq!(Projects::new().view().projects.len(), 1);
        let s = Settings::new();
        assert_eq!(s.view().activity.len(), 30);
        assert_eq!(pollster::block_on(s.handle(SettingsEvent::LoadMore)).loaded, "Loaded 60");
        pollster::block_on(s.handle(SettingsEvent::LoadMore));
        assert_eq!(pollster::block_on(s.handle(SettingsEvent::LoadMore)).activity.len(), 90);
        assert_eq!(pollster::block_on(s.handle(SettingsEvent::Refresh)).loaded, "Loaded 30");
    }
}

/// Schedules the weekly reminder and checks it is pending with its trigger, data and a next showing
/// within a week.
/// Signs in with Google or Apple and keeps the ID token. Returns what to show.
async fn sign_in(google: bool) -> String {
    let token = if google {
        let Some(g) = google_sign_in::google_sign_in() else { return t!("Sign-in is not available") };
        if GOOGLE_SERVER_CLIENT_ID.is_empty() || GOOGLE_IOS_CLIENT_ID.is_empty() {
            return t!("Add the Google client IDs to try it");
        }
        let request = google_sign_in::GoogleSignInRequest {
            server_client_id: GOOGLE_SERVER_CLIENT_ID.into(),
            ios_client_id: GOOGLE_IOS_CLIENT_ID.into(),
            nonce: None,
        };
        match g.sign_in(request).await {
            Ok(c) => c.id_token,
            Err(google_sign_in::GoogleSignInError::Cancelled) => return t!("Sign-in cancelled"),
            Err(e) => return t!("Sign-in failed: {detail}", detail = e.to_string()),
        }
    } else {
        let Some(a) = apple_sign_in::apple_sign_in() else { return t!("Sign-in is not available") };
        // Android signs in on the web: it needs a Services ID and a return URL (`web`).
        let request = apple_sign_in::AppleSignInRequest { nonce: None, request_name_and_email: true, web: None };
        match a.sign_in(request).await {
            Ok(c) => c.id_token,
            Err(apple_sign_in::AppleSignInError::Cancelled) => return t!("Sign-in cancelled"),
            Err(e) => return t!("Sign-in failed: {detail}", detail = e.to_string()),
        }
    };
    if let Some(s) = storage::secure_storage() {
        let _ = s.set(TOKEN.into(), token);
    }
    if google { t!("Signed in with Google") } else { t!("Signed in with Apple") }
}

async fn weekly_reminder(n: &dyn notifications::Notifications) -> Option<String> {
    use notifications::{PermissionStatus, Trigger};
    let status = n.request_permission(Default::default()).await.ok()?;
    if !matches!(status, PermissionStatus::Granted | PermissionStatus::Provisional) {
        return None;
    }
    let trigger = Trigger::Weekly { weekday: 1, hour: 9, minute: 0 };
    let mut reminder = notifications::Notification::new("weekly", t!("Tasks"), t!("Plan the week"), trigger.clone());
    reminder.data.insert("kind".into(), "weekly".into());
    n.schedule(reminder).await.ok()?;
    let pending = n.pending().await.ok()?;
    let s = pending.iter().find(|s| s.notification.id == "weekly")?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
    let next = s.next_ms?;
    let week = 7 * 24 * 3600 * 1000;
    let ok = s.notification.trigger == trigger
        && s.notification.data.get("kind").map(String::as_str) == Some("weekly")
        && next > now
        && next <= now + week;
    Some(if ok { t!("Every Monday at 09:00") } else { t!("Scheduling failed") })
}
