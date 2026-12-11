import PdfUI
import SwiftUI

/// `pdf_view(id, path)` of the `pdf` module: PDFKit's `PDFView`, the whole size offered.
struct PdfViewView: View {
    let id: String
    let path: String

    var body: some View {
        RNPdf(id: id, path: path)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
