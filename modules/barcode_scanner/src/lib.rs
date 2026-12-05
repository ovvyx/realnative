//! QR codes and barcodes: read live by the camera (`barcode_camera`, a native view) or from an image
//! file (`scan_image`). iOS: AVFoundation and Vision; Android: CameraX and zxing-cpp (open source,
//! on the device, no network). What a code holds (a link, Wi-Fi, a contact, ...) is read in Rust:
//! [`content`].
use realnative::prelude::*;
use realnative::rn;

uniffi::setup_scaffolding!();

mod content;
pub use content::{Content, WifiSecurity, content};

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum BarcodeScannerError {
    #[error("platform failure: {detail}")]
    Platform { detail: String },
}

// Unexpected errors thrown by an adapter arrive as this variant.
impl From<uniffi::UnexpectedUniFFICallbackError> for BarcodeScannerError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Platform { detail: e.reason }
    }
}

/// The symbologies both platforms read.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BarcodeFormat {
    Qr,
    MicroQr,
    DataMatrix,
    Aztec,
    Pdf417,
    Ean8,
    Ean13,
    UpcA,
    UpcE,
    Code39,
    Code93,
    Code128,
    Itf,
    Codabar,
    DataBar,
    DataBarExpanded,
    DataBarLimited,
    /// Read by the platform but not one of the above.
    Other,
}

impl BarcodeFormat {
    /// "QR code", "EAN-13", ...
    pub fn name(self) -> &'static str {
        match self {
            Self::Qr => "QR code",
            Self::MicroQr => "Micro QR code",
            Self::DataMatrix => "Data Matrix",
            Self::Aztec => "Aztec",
            Self::Pdf417 => "PDF417",
            Self::Ean8 => "EAN-8",
            Self::Ean13 => "EAN-13",
            Self::UpcA => "UPC-A",
            Self::UpcE => "UPC-E",
            Self::Code39 => "Code 39",
            Self::Code93 => "Code 93",
            Self::Code128 => "Code 128",
            Self::Itf => "ITF",
            Self::Codabar => "Codabar",
            Self::DataBar => "GS1 DataBar",
            Self::DataBarExpanded => "GS1 DataBar Expanded",
            Self::DataBarLimited => "GS1 DataBar Limited",
            Self::Other => "Barcode",
        }
    }

    /// A two-dimensional code (QR, Data Matrix, Aztec, PDF417), not a linear barcode.
    pub fn is_2d(self) -> bool {
        matches!(self, Self::Qr | Self::MicroQr | Self::DataMatrix | Self::Aztec | Self::Pdf417)
    }
}

/// One code read.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Barcode {
    pub format: BarcodeFormat,
    /// The decoded text (binary content as the platform renders it).
    pub text: String,
}

/// UI-scoped: the camera permission is asked over the visible UI, and the codes come from the
/// `barcode_camera` view on screen.
#[rn::platform(scope = "ui")]
pub trait BarcodeScanner: Send + Sync {
    /// Asks for the camera permission if the user has not answered yet (the system prompt); `true`
    /// when the camera may be used. After a refusal it only reports `false` (the user changes it in
    /// the system settings).
    async fn request_camera(&self) -> Result<bool, BarcodeScannerError>;
    /// Waits for the next code the `barcode_camera` view reads. A code held in front of the camera is
    /// reported once (again only after it was out of view for two seconds). Call it in a loop while
    /// the scanning screen is shown.
    async fn next_scan(&self) -> Result<Barcode, BarcodeScannerError>;
    /// Every code in an image file (a photo picked from the library), top to bottom.
    async fn scan_image(&self, path: String) -> Result<Vec<Barcode>, BarcodeScannerError>;
}

/// The back camera's picture, reading codes while `active` (they arrive through
/// [`BarcodeScanner::next_scan`]); `torch` turns the light on. Without the camera permission it stays
/// black: ask with [`BarcodeScanner::request_camera`] first. Takes the whole size offered.
#[rn::native_view]
pub fn barcode_camera(active: bool, torch: bool) -> View;
