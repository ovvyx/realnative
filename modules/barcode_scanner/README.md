# barcode_scanner

QR codes and barcodes, read live by the camera or from an image file. iOS: **AVFoundation**
(`AVCaptureMetadataOutput`, the system's reader) and **Vision** for images. Android: **CameraX** and
**zxing-cpp** (open source, on the device: no network, no Google Play services). What a code holds is
read in Rust: `barcode_scanner::content(text)`.

Formats: QR, Micro QR, Data Matrix, Aztec, PDF417, EAN-8, EAN-13, UPC-A, UPC-E, Code 39, Code 93,
Code 128, ITF, Codabar, GS1 DataBar (and Expanded, Limited). On iOS a UPC-A code reads as EAN-13 with
a leading 0, as the system reports it.

## Setup

1. `app-logic/Cargo.toml` (the contract) and `app-ui/Cargo.toml` (the camera view):
   ```toml
   barcode-scanner = { package = "realnative-barcode-scanner", version = "0.1.0-alpha.10" }
   ```
2. Nothing to pass at startup: the adapter is UI-scoped (created with the UI). The camera
   permission and its text come from the module (`NSCameraUsageDescription`, `CAMERA`).

## Use

```rust
// app-ui: the camera picture, reading while `active`.
use barcode_scanner::barcode_camera;
zstack![barcode_camera(vm.camera, vm.torch).absolute_fill(), overlay]
```

```rust
// app-logic: ask for the camera, then take the codes as they come.
let scanner = barcode_scanner::barcode_scanner().expect("the UI is shown");
if scanner.request_camera().await? {
    realnative_logic::spawn(async move {
        while let Ok(code) = scanner.next_scan().await {
            // code.format (BarcodeFormat::Qr, ::Ean13, ...), code.text
            match barcode_scanner::content(&code.text) {
                Content::Url(url) => { /* open it */ }
                Content::Wifi { ssid, password, .. } => { /* show the password */ }
                _ => {}
            }
            realnative_logic::notify_ui();
        }
    });
}
// A photo (e.g. from photo_picker): every code in it, top to bottom.
let codes = scanner.scan_image(path).await?;
```

A code held in front of the camera is reported once; it is reported again only after it was out of
view for two seconds. `content` reads links, `WIFI:`, `mailto:` / `MATMSG:`, `tel:`, `sms:` /
`SMSTO:`, `geo:`, vCard and `MECARD:`; anything else is `Content::Text`.

A complete app: `examples/barcode` (scanner, history, actions per content).
