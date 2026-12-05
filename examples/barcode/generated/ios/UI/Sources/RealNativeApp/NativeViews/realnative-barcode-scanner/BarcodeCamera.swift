import BarcodeScannerUI
import SwiftUI

/// `barcode_camera(active, torch)` of the `barcode_scanner` module: the whole size offered.
struct BarcodeCameraView: View {
    let active: Bool
    let torch: Bool

    var body: some View {
        BarcodeCamera(active: active, torch: torch)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
