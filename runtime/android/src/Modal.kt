package dev.realnative.runtime

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider

/**
 * `modal(cond, view, on_dismiss)`: [content] over the whole screen, tab bar included, while
 * [presented], shown and hidden without animation. The content draws its
 * own backdrop (no system dim); the back button runs [onDismiss], which clears the flag in app logic.
 */
@Composable
fun RNModal(presented: Boolean, onDismiss: () -> Unit, content: @Composable () -> Unit) {
    if (!presented) return
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        val window = (LocalView.current.parent as? DialogWindowProvider)?.window
        SideEffect {
            window?.setDimAmount(0f)
            window?.setWindowAnimations(0)
        }
        // Above the keyboard: a sheet's text field stays in view while typing.
        Box(Modifier.fillMaxSize().imePadding(), propagateMinConstraints = true) { content() }
    }
}
