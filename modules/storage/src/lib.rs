//! Platform contracts for local data: where the app may write files (`AppPaths`) and secrets in the
//! Keychain / Android Keystore (`SecureStorage`), plus SQLite (`rusqlite`, compiled in) opened in the
//! app's data directory, and a key-value store on it ([`kv`]). Secrets (tokens, passwords) never go
//! into SQLite, the key-value store or plain files.
use realnative::rn;
use serde::{Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

pub use rusqlite;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum StorageError {
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

impl From<uniffi::UnexpectedUniFFICallbackError> for StorageError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// Directories the app owns (created by the adapter).
#[rn::platform]
pub trait AppPaths: Send + Sync {
    /// Kept until the app is deleted, backed up by the system: iOS Application Support, Android
    /// `filesDir`.
    fn data_dir(&self) -> String;
    /// May be cleared by the system when space is low: iOS Caches, Android `cacheDir`.
    fn cache_dir(&self) -> String;
}

/// Small secrets: iOS Keychain, Android Keystore-backed encryption (Tink). Not for bulk data.
#[rn::platform]
pub trait SecureStorage: Send + Sync {
    fn get(&self, key: String) -> Result<Option<String>, StorageError>;
    fn set(&self, key: String, value: String) -> Result<(), StorageError>;
    fn delete(&self, key: String) -> Result<(), StorageError>;
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("no AppPaths installed: pass one to RealNative.install(Platform(..))")]
    NotInstalled,
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

/// Opens (creates) `<data_dir>/<name>` and brings it to the latest schema: `migrations[i]` runs once,
/// in order, tracked by `PRAGMA user_version`. Append new migrations; never edit applied ones.
pub fn open_db(name: &str, migrations: &[&str]) -> Result<rusqlite::Connection, DbError> {
    let dir = app_paths().ok_or(DbError::NotInstalled)?.data_dir();
    open_db_at(PathBuf::from(dir).join(name), migrations)
}

/// [`open_db`] at an explicit path (tests).
pub fn open_db_at(path: PathBuf, migrations: &[&str]) -> Result<rusqlite::Connection, DbError> {
    let mut db = rusqlite::Connection::open(path)?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "foreign_keys", "ON")?;
    let done: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in migrations.iter().enumerate().skip(done as usize) {
        let tx = db.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as i64 + 1)?;
        tx.commit()?;
    }
    Ok(db)
}

/// Key-value store for settings and small state: synchronous, typed with
/// serde, read from memory. Kept in `<data_dir>/kv.db` (SQLite, WAL), every write is durable before
/// `set` returns. Not for secrets ([`SecureStorage`]) or large or queried data ([`open_db`]).
///
/// ```ignore
/// let kv = storage::kv()?;
/// kv.set("sort_by_title", &true)?;
/// let sort: bool = kv.get("sort_by_title").unwrap_or(false);
/// ```
pub struct Kv {
    db: Mutex<rusqlite::Connection>,
    /// All entries as JSON text, loaded when opened.
    cache: Mutex<HashMap<String, String>>,
}

const KV_SCHEMA: &str = "CREATE TABLE kv (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL) WITHOUT ROWID";

/// The app's key-value store, opened on first use. Fails only before `AppPaths` is installed or when
/// the file cannot be opened.
pub fn kv() -> Result<&'static Kv, DbError> {
    static KV: OnceLock<Kv> = OnceLock::new();
    if let Some(kv) = KV.get() {
        return Ok(kv);
    }
    let dir = app_paths().ok_or(DbError::NotInstalled)?.data_dir();
    let kv = Kv::open(PathBuf::from(dir).join("kv.db"))?;
    Ok(KV.get_or_init(|| kv))
}

impl Kv {
    /// A store at an explicit path (tests, or a second store).
    pub fn open(path: PathBuf) -> Result<Self, DbError> {
        let db = open_db_at(path, &[KV_SCHEMA])?;
        let cache = {
            let mut st = db.prepare("SELECT key, value FROM kv")?;
            st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                .collect::<Result<HashMap<_, _>, _>>()?
        };
        Ok(Self { db: Mutex::new(db), cache: Mutex::new(cache) })
    }

    /// The value stored under `key`, or `None` when it is missing or no longer reads as `T`.
    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let cache = self.cache.lock().unwrap();
        serde_json::from_str(cache.get(key)?).ok()
    }

    pub fn set<T: Serialize + ?Sized>(&self, key: &str, value: &T) -> Result<(), DbError> {
        let json = serde_json::to_string(value)?;
        let db = self.db.lock().unwrap();
        db.execute(
            "INSERT INTO kv (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            (key, &json),
        )?;
        self.cache.lock().unwrap().insert(key.to_string(), json);
        Ok(())
    }

    pub fn contains(&self, key: &str) -> bool {
        self.cache.lock().unwrap().contains_key(key)
    }

    pub fn remove(&self, key: &str) -> Result<(), DbError> {
        let db = self.db.lock().unwrap();
        db.execute("DELETE FROM kv WHERE key = ?1", [key])?;
        self.cache.lock().unwrap().remove(key);
        Ok(())
    }

    /// All keys, sorted.
    pub fn keys(&self) -> Vec<String> {
        let mut keys: Vec<_> = self.cache.lock().unwrap().keys().cloned().collect();
        keys.sort();
        keys
    }

    pub fn clear(&self) -> Result<(), DbError> {
        let db = self.db.lock().unwrap();
        db.execute("DELETE FROM kv", [])?;
        self.cache.lock().unwrap().clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_run_once_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let m1 = ["CREATE TABLE card (word TEXT PRIMARY KEY)"];
        let db = open_db_at(path.clone(), &m1).unwrap();
        db.execute("INSERT INTO card VALUES ('Hund')", []).unwrap();
        drop(db);
        let m2 = [m1[0], "ALTER TABLE card ADD COLUMN translation TEXT NOT NULL DEFAULT ''"];
        let db = open_db_at(path, &m2).unwrap();
        let (n, v): (i64, i64) = db
            .query_row("SELECT count(*), (SELECT user_version FROM pragma_user_version) FROM card", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!((n, v), (1, 2));
    }

    #[test]
    fn kv_typed_values_survive_reopen() {
        #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
        struct Filter {
            done: bool,
            tags: Vec<String>,
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kv.db");
        let kv = Kv::open(path.clone()).unwrap();
        kv.set("sort", &true).unwrap();
        kv.set("name", "Ann").unwrap();
        kv.set("filter", &Filter { done: false, tags: vec!["home".into()] }).unwrap();
        kv.set("sort", &false).unwrap();
        kv.set("gone", &1).unwrap();
        kv.remove("gone").unwrap();
        drop(kv);

        let kv = Kv::open(path).unwrap();
        assert_eq!(kv.get::<bool>("sort"), Some(false));
        assert_eq!(kv.get::<String>("name").as_deref(), Some("Ann"));
        assert_eq!(kv.get::<Filter>("filter"), Some(Filter { done: false, tags: vec!["home".into()] }));
        assert_eq!(kv.get::<i64>("name"), None, "wrong type reads as missing");
        assert!(!kv.contains("gone"));
        assert_eq!(kv.keys(), ["filter", "name", "sort"]);
        kv.clear().unwrap();
        assert!(kv.keys().is_empty());
    }
}
