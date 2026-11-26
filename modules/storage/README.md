# storage

Local data for app logic:
- **SQLite** (`rusqlite`, compiled in: the same SQLite on both platforms) in the app's data directory,
  with numbered migrations: `storage::open_db("app.db", &MIGRATIONS)`.
- **AppPaths**: data directory (kept, backed up: iOS Application Support, Android `filesDir`) and cache
  directory (may be cleared by the system).
- **SecureStorage** for secrets (tokens): iOS **Keychain**; Android values encrypted with **Tink**
  (AES-256-GCM) under a master key in the **Android Keystore**. Never put secrets into SQLite.

## Setup (once)

1. `app-logic/Cargo.toml`: `storage = { path = "<framework>/modules/storage" }`
2. Pass the adapters:
   - iOS: `RealNative.install(Platform(appPaths: FileManagerAppPaths(), secureStorage: KeychainSecureStorage()))`
   - Android: `RealNative.install(Platform(appPaths = AndroidAppPaths(this), secureStorage = KeystoreSecureStorage(this)))`
3. Use it from app logic:
   ```rust
   const MIGRATIONS: [&str; 1] = ["CREATE TABLE card (id TEXT PRIMARY KEY, word TEXT NOT NULL)"];
   let db = storage::open_db("app.db", &MIGRATIONS)?;          // rusqlite::Connection
   let token = storage::secure_storage().unwrap().get("token".into())?;
   ```

## Tests
- Rust: `cargo test -p storage` (migrations).
- iOS: the adapter tests (`Tests/`) run against an app's logic library; not wired to the RealNative
  package yet (see ADR-0016).
- Android: `./gradlew :realnative-storage:connectedDebugAndroidTest` in an app's `native/android`.
