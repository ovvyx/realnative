package dev.realnative.runtime

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.ime
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController

/** When a scroll view hides the keyboard while it is dragged. */
enum class RNKeyboardDismiss {
    /** Dragging leaves the keyboard up. */
    NONE,
    /** The keyboard goes when a drag begins. */
    ON_DRAG,
    /** iOS follows the finger; here the same as [ON_DRAG]. */
    INTERACTIVE,
}

/**
 * The keyboard behavior of a scroll view (put before its scroll modifier): a tap that no button,
 * pressable or text field inside takes hides the keyboard (unless [persistTaps]); a drag by the
 * user hides it as [dismiss] says.
 */
fun Modifier.rnScrollKeyboard(persistTaps: Boolean, dismiss: RNKeyboardDismiss): Modifier = composed {
    val focus = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    val hide = { focus.clearFocus(); keyboard?.hide() }
    // Only while the keyboard is up; the taps are never consumed, so the views around get them too.
    val imeUp by rememberUpdatedState(WindowInsets.ime.getBottom(LocalDensity.current) > 0)
    var m: Modifier = Modifier
    if (!persistTaps) {
        m = m.pointerInput(Unit) {
            awaitEachGesture {
                // After the views inside: a tap one of them took (consumed) is theirs; a drag is the scroll's.
                awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Final)
                if (waitForUpOrCancellation(PointerEventPass.Final) != null && imeUp) hide()
            }
        }
    }
    if (dismiss != RNKeyboardDismiss.NONE) {
        val connection = remember {
            object : NestedScrollConnection {
                override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                    if (source == NestedScrollSource.UserInput && available != Offset.Zero) hide()
                    return Offset.Zero
                }
            }
        }
        m = m.nestedScroll(connection)
    }
    this.then(m)
}
