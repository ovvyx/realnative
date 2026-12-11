package dev.realnative.examples.reader.ui

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import dev.realnative.nm.pdf.RNPdf
import dev.realnative.runtime.rnFillOffer

/** `pdf_view(id, path)` of the `pdf` module: PDFium pages in Compose, the whole size offered. */
@Composable
fun PdfViewView(id: String, path: String, modifier: Modifier) {
    RNPdf(id, path, modifier.rnFillOffer(width = true, height = true).fillMaxSize())
}
