# pdf

A PDF viewer for RealNative apps: `pdf_view` shows a document with its pages scrolled or turned,
zoomed with two fingers or a double tap, its links followed, and app logic moving it to a page,
zooming it, searching it and opening protected documents.

| | iOS | Android |
|---|---|---|
| View | PDFKit's `PDFView` | pages drawn by PDFium (`io.legere:pdfiumandroid`) in a Compose list or pager |
| Layouts | continuous, horizontal, one page at a time (`UIPageViewController`), single page | the same, with `LazyColumn` / `LazyRow` / `HorizontalPager` |
| Search | `PDFDocument.findString` | PDFium text pages |
| Page as a picture | `PDFPage.thumbnail` | PDFium into a `Bitmap` |

No permission is needed: the view reads a file the app can already read (its bundle, its own
directories, a copy from the `files` picker).

This is a **UI-scoped** contract (`#[rn::platform(scope = "ui")]`): the generated root view installs
the adapter (`makePdf()` / `rememberPdf()`). Nothing to pass to `Platform`.

```rust
use pdf::{pdf_view, PdfEvent, PdfOptions};

// UI: the view takes the whole size offered; `id` names it for app logic.
pdf_view("reader", &vm.path).flex(1.0)

// App logic: how it shows, and where.
let p = pdf::pdf().expect("installed by the root view");
p.set_options("reader".into(), PdfOptions { paging: true, ..Default::default() }).await?;
p.go_to_page("reader".into(), 3, true).await?;
p.set_scale("reader".into(), 2.0).await?;                    // 1: the page fitted
let matches = p.search("reader".into(), "water".into()).await?;
p.show_match("reader".into(), 1).await?;

// What the user does comes back as events, for every view.
realnative_logic::spawn(async move {
    while let Ok(e) = p.next_event().await {
        match e {
            PdfEvent::Loaded { pages, outline, .. } => { /* the table of contents */ }
            PdfEvent::PageChanged { page, pages, .. } => { /* "Page 2 of 4" */ }
            PdfEvent::LinkPressed { uri, .. } => { /* open it, or not */ }
            PdfEvent::PasswordRequired { wrong_password, .. } => { /* ask for one */ }
            _ => {}
        }
    }
});

// A page as a PNG in the app's cache (a cover, a thumbnail), no view needed.
let png = pdf::thumbnail(&path, 1, 240).await?;
```

## Behaviour worth knowing

- `PdfOptions` changes keep the page the user is on; `page` and `scale` count only when the document
  opens. Options set before the view is on screen wait for it.
- `PageChanged` reports the page mostly in view: when scrolling, the one under the view's middle.
- Links to the document's own pages move the view by themselves; links to anything else only come
  as `LinkPressed`, and the app decides whether to open them.
- `Tapped` gives page points from the page's top-left corner (1/72 inch, the same on both
  platforms), for taps not on a link.
- A protected document gives `PasswordRequired`; set `PdfOptions::password` to open it.
  `wrong_password` says the one given did not.
- iOS lets the user select and copy text (PDFKit's own selection); Android shows pages as pictures,
  without selection.
- Android 7 has a small heap for bitmaps: pages zoomed far in are drawn at a lower resolution there
  rather than failing.

## Tests

UI tests of the Reader example (`examples/reader`): `ReaderUITests` (iOS) and `ReaderUiTest`
(Android). They follow links, tap pages, move through the table of contents, zoom with buttons, a
double tap and two fingers, search, switch layouts, open the locked copy and draw the cover.
