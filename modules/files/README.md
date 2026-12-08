# files

Documents for RealNative apps: the system document picker, saving a copy where the user chooses,
the share sheet, and opening a file in a viewer or another app.

| | iOS | Android |
|---|---|---|
| Pick | `UIDocumentPickerViewController` (copies) | `ACTION_OPEN_DOCUMENT` (Storage Access Framework) |
| Save a copy | `UIDocumentPickerViewController` (export) | `ACTION_CREATE_DOCUMENT` |
| Share | `UIActivityViewController` | `ACTION_SEND` / `ACTION_SEND_MULTIPLE` through the chooser |
| Open | Quick Look (`QLPreviewController`) | `ACTION_VIEW` |

None of them needs a permission: the pickers run out of process and hand the app only what the user
chose. Files go to other apps on Android through the module's own `FileProvider`
(`${applicationId}.realnative.files`).

This is a **UI-scoped** contract (`#[rn::platform(scope = "ui")]`): the generated root view installs
the adapter (`makeFiles()` / `rememberFiles()`). Nothing to pass to `Platform`.

```rust
// Pick: copies in the app's cache, with the original names.
let pdf = files::pick_one(&["application/pdf"]).await?;   // None when cancelled
let photos = files::pick_many(&["image/*"]).await?;       // empty when cancelled

files::save(&path).await?;                                // false when cancelled
let r = files::share_files(&[&path]).await?;              // r.completed, r.target
files::share_text("See you at 7").await?;
files::open(&path).await?;                                // FilesError::NoApp: nothing shows it

// Everything the helpers do not cover:
let f = files::files().expect("installed by the root view");
f.share(files::ShareContent {
    text: Some("Report".into()),
    files: vec![path.clone()],
    subject: Some("Monthly report".into()),
    ..Default::default()
}).await?;
```

Reading and writing the app's own files is plain `std::fs`; the directories come from the `storage`
module (`AppPaths`).

## Behaviour worth knowing

- Picked files are copies (`<cache>/picked/<uuid>/<name>` on Android, `tmp/picked/…` on iOS): move
  what you keep into the app's own directories; the system may clear the cache.
- `ShareResult::completed`: on iOS the target finished its work (a mail sent, a copy made); on
  Android the user picked a target, which is all Android reports. `target` names it (an iOS activity
  type, an Android component).
- `open` on iOS shows Quick Look, which carries the system's share and "Open in…" options; on
  Android it starts the app the user picks for the file's type, and `NoApp` comes when there is none.
- Sharing files from outside the app's files and cache directories copies them into the cache first
  (Android), since the `FileProvider` serves only those two.

## Tests

UI tests of the Documents example (`examples/documents`): `DocumentsUITests` (iOS) and
`DocumentsUiTest` (Android). They save, share, export, import back and open a note through the real
system sheets.
