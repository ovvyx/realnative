package dev.realnative.runtime

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.UriHandler

/** System confirmation dialog (Material3 `AlertDialog`), twin of SwiftUI `.alert` with two buttons. */
@Composable
fun RNConfirm(
    title: String, message: String, action: String, cancel: String, destructive: Boolean,
    onConfirm: () -> Unit, onDismiss: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { Text(message) },
        confirmButton = {
            TextButton(onClick = { onDismiss(); onConfirm() }) {
                if (destructive) Text(action, color = MaterialTheme.colorScheme.error) else Text(action)
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(cancel) } },
    )
}

/** System alert with one button, shown while app logic says so. */
@Composable
fun RNAlert(title: String, message: String, ok: String, onDismiss: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { Text(message) },
        confirmButton = { TextButton(onClick = onDismiss) { Text(ok) } },
    )
}

/** Opens a link with the system; a malformed or unhandled URL is ignored. */
fun UriHandler.rnOpen(url: String) {
    runCatching { openUri(url) }
}
