//! App logic of Documents: a note saved as a text file, documents imported with the system picker,
//! each opened, shared or saved elsewhere. The documents are plain files in the app's data directory
//! (`std::fs`); the `files` module brings in the system screens.
use files::FilesError;
use locon::t;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

uniffi::setup_scaffolding!();
// Localization (Locon): locales/*.json embedded; the UI reads its strings from here.
realnative_l10n::setup!(source = "en");
realnative_logic::setup!();

/// One document in the list.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct DocRow {
    pub id: String,
    pub name: String,
    pub detail: String,
}

/// Everything the screen shows.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct DocumentsVm {
    pub draft: String,
    pub can_save_note: bool,
    pub docs: Vec<DocRow>,
    pub empty: bool,
    pub message: String,
    pub has_message: bool,
}

#[derive(uniffi::Enum, Clone, Debug)]
pub enum DocumentsEvent {
    Appeared,
    DraftChanged(String),
    SaveNote,
    ShareNote,
    Import,
    Open(String),
    Share(String),
    SaveCopy(String),
    Remove(String),
}

#[derive(Default)]
struct State {
    draft: String,
    message: String,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap();
    f(g.get_or_insert_with(State::default))
}

/// `<data dir>/documents`; a temporary directory where no platform is installed (unit tests).
fn dir() -> PathBuf {
    let base = storage::app_paths().map_or_else(|| std::env::temp_dir().join("documents-tests"), |p| PathBuf::from(p.data_dir()));
    let d = base.join("documents");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// A file name for the note: its first line, without characters file systems refuse.
fn note_name(text: &str) -> String {
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let clean: String = first.chars().filter(|c| !"/\\:*?\"<>|".contains(*c) && !c.is_control()).take(40).collect();
    let clean = clean.trim();
    format!("{}.txt", if clean.is_empty() { t!("Note") } else { clean.to_string() })
}

/// `name`, or `name (1).ext`, `name (2).ext`… if taken.
fn unique(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() {
        return p;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    (1..).map(|i| dir.join(format!("{stem} ({i}){ext}"))).find(|p| !p.exists()).unwrap()
}

fn size_text(bytes: u64) -> String {
    match bytes {
        b if b < 1024 => t!("{n} bytes", n = b.to_string()),
        b if b < 1024 * 1024 => t!("{n} KB", n = format!("{:.1}", b as f64 / 1024.0)),
        b => t!("{n} MB", n = format!("{:.1}", b as f64 / 1024.0 / 1024.0)),
    }
}

fn docs() -> Vec<DocRow> {
    let mut v: Vec<(String, u64)> = std::fs::read_dir(dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.file_name().to_string_lossy().to_string(), e.metadata().ok().filter(|m| m.is_file())?.len())))
        .collect();
    v.sort_by_key(|(n, _)| n.to_lowercase());
    v.into_iter()
        .map(|(name, size)| DocRow { id: name.clone(), detail: format!("{} · {}", size_text(size), files::mime_type_of(&name)), name })
        .collect()
}

fn error_line(e: &FilesError) -> String {
    match e {
        FilesError::NoApp => t!("No app on this device opens this file"),
        FilesError::NotFound { .. } => t!("The file is gone"),
        FilesError::Platform { detail } => t!("Something went wrong: {error}", error = detail.clone()),
    }
}

fn path_of(name: &str) -> String {
    dir().join(name).to_string_lossy().to_string()
}

#[derive(uniffi::Object, Default)]
pub struct Documents;

#[uniffi::export]
impl Documents {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self
    }

    pub fn view(&self) -> DocumentsVm {
        let docs = docs();
        with(|s| DocumentsVm {
            draft: s.draft.clone(),
            can_save_note: !s.draft.trim().is_empty(),
            empty: docs.is_empty(),
            docs,
            has_message: !s.message.is_empty(),
            message: s.message.clone(),
        })
    }

    pub async fn handle(&self, event: DocumentsEvent) -> DocumentsVm {
        let message = match event {
            DocumentsEvent::Appeared => None,
            DocumentsEvent::DraftChanged(text) => {
                with(|s| s.draft = text);
                None
            }
            DocumentsEvent::SaveNote => {
                let text = with(|s| s.draft.clone());
                let path = unique(&dir(), &note_name(&text));
                Some(match std::fs::write(&path, text) {
                    Ok(()) => {
                        with(|s| s.draft.clear());
                        t!("Saved {name}", name = path.file_name().unwrap().to_string_lossy().to_string())
                    }
                    Err(e) => t!("Something went wrong: {error}", error = e.to_string()),
                })
            }
            DocumentsEvent::ShareNote => {
                let text = with(|s| s.draft.clone());
                Some(match files::share_text(&text).await {
                    Ok(r) if r.completed => t!("Shared"),
                    Ok(_) => t!("Not shared"),
                    Err(e) => error_line(&e),
                })
            }
            DocumentsEvent::Import => Some(match files::pick_many(&[]).await {
                Ok(picked) if picked.is_empty() => t!("Nothing imported"),
                Ok(picked) => {
                    let mut names = vec![];
                    for f in picked {
                        let dest = unique(&dir(), &f.name);
                        // The picked copy is in the cache: move it, or copy across file systems.
                        if std::fs::rename(&f.path, &dest).is_err() {
                            let _ = std::fs::copy(&f.path, &dest);
                            let _ = std::fs::remove_file(&f.path);
                        }
                        names.push(dest.file_name().unwrap().to_string_lossy().to_string());
                    }
                    t!("Imported {names}", names = names.join(", "))
                }
                Err(e) => error_line(&e),
            }),
            DocumentsEvent::Open(name) => match files::open(&path_of(&name)).await {
                Ok(()) => None,
                Err(e) => Some(error_line(&e)),
            },
            DocumentsEvent::Share(name) => Some(match files::share_files(&[&path_of(&name)]).await {
                Ok(r) if r.completed => t!("Shared"),
                Ok(_) => t!("Not shared"),
                Err(e) => error_line(&e),
            }),
            DocumentsEvent::SaveCopy(name) => Some(match files::save(&path_of(&name)).await {
                Ok(true) => t!("Saved a copy of {name}", name = name),
                Ok(false) => t!("Not saved"),
                Err(e) => error_line(&e),
            }),
            DocumentsEvent::Remove(name) => Some(match std::fs::remove_file(path_of(&name)) {
                Ok(()) => t!("Removed {name}", name = name),
                Err(e) => t!("Something went wrong: {error}", error = e.to_string()),
            }),
        };
        if let Some(m) = message {
            with(|s| s.message = m);
        }
        self.view()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(note_name("  \nShopping: milk/bread\nmore"), "Shopping milkbread.txt");
        assert_eq!(note_name("   "), "Note.txt");
        let d = std::env::temp_dir().join(format!("documents-unique-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), "").unwrap();
        std::fs::write(d.join("a (1).txt"), "").unwrap();
        assert_eq!(unique(&d, "a.txt").file_name().unwrap(), "a (2).txt");
        assert_eq!(unique(&d, "b.txt").file_name().unwrap(), "b.txt");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_note_becomes_a_file() {
        let d = Documents::new();
        pollster::block_on(d.handle(DocumentsEvent::DraftChanged("Unit test note\nbody".into())));
        let v = pollster::block_on(d.handle(DocumentsEvent::SaveNote));
        let row = v.docs.iter().find(|r| r.name.starts_with("Unit test note")).expect("saved");
        assert!(row.detail.ends_with("text/plain"), "{}", row.detail);
        assert!(v.draft.is_empty());
        let name = row.name.clone();
        let v = pollster::block_on(d.handle(DocumentsEvent::Remove(name.clone())));
        assert!(!v.docs.iter().any(|r| r.name == name));
        // Without a UI the system screens report it.
        let v = pollster::block_on(d.handle(DocumentsEvent::Import));
        assert!(v.message.starts_with("Something went wrong"), "{}", v.message);
    }
}
