// Built-in controls: drawn by RealNative (identical on both platforms) with full semantics:
// role Button, merged label, disabled state, keyboard activation (spec §3.4). Touch areas are at
// least 48 × 48 dp and can be larger / shaped (HitArea.kt).
package dev.realnative.runtime

import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import android.app.Activity
import android.content.pm.ApplicationInfo
import androidx.compose.foundation.background
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.indication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.material3.ripple
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.draw.clip
import kotlinx.coroutines.launch
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.DisposableEffect
import androidx.activity.ComponentActivity
import androidx.activity.enableEdgeToEdge
import android.view.WindowManager
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/** `button(label)`: primary button, min height 48, label centered. */
@Composable
fun RNButton(
    title: String,
    enabled: Boolean = true,
    modifier: Modifier = Modifier,
    hitSlop: Float = 0f,
    hitShape: RNHitShape = RNHitShape.Rect,
    /** Unset: the platform's ripple. Set: dims to it instead, then fades back. */
    pressedOpacity: Float? = null,
    onLongPress: (() -> Unit)? = null,
    onClick: () -> Unit,
) {
    val inherited = LocalRNInheritedActions.current
    val shape = RoundedCornerShape(10.dp)
    val interactions = remember { MutableInteractionSource() }
    val dim = rememberRNPressDim(pressedOpacity ?: 1f)
    Box(
        modifier
            .rnPressSemantics(enabled, onClick, onLongPress)
            .then(if (inherited.isEmpty()) Modifier else Modifier.semantics { customActions = inherited })
            .rnTap(enabled, hitSlop, hitShape, dim.onPressedChange, onClick, onLongPress, interactions.takeIf { pressedOpacity == null })
            .graphicsLayer { alpha = if (enabled) dim.alpha else 1f }
            .heightIn(min = 48.dp)
            .clip(shape)
            .background(if (enabled) RNColor.primary else RNColor.disabled)
            .indication(interactions, ripple(color = RNColor.onPrimary))
            .padding(horizontal = 16.dp),
        contentAlignment = Alignment.Center,
    ) {
        RNText(title, RNTextStyle.BUTTON, if (enabled) RNColor.onPrimary else RNColor.onDisabled)
    }
}

/** The pressed look of a `pressable` (and a `button` given `pressed_opacity`): see [rememberRNPressDim]. */
class RNPressDim internal constructor(private val value: Animatable<Float, *>, val onPressedChange: (Boolean) -> Unit) {
    val alpha: Float get() = value.value
}

/**
 * Dims to [pressedOpacity] on press and fades back over 250 ms on release, so that even a tap too
 * quick for a frame of the pressed state shows (as a fade from it).
 */
@Composable
fun rememberRNPressDim(pressedOpacity: Float): RNPressDim {
    val scope = rememberCoroutineScope()
    val opacity by rememberUpdatedState(pressedOpacity)
    return remember {
        val value = Animatable(1f)
        RNPressDim(value) { pressed ->
            scope.launch {
                if (pressed) value.snapTo(opacity) else {
                    if (value.value == 1f) value.snapTo(opacity)
                    value.animateTo(1f, tween(250, easing = FastOutSlowInEasing))
                }
            }
        }
    }
}

/**
 * Screen reader actions an enclosing native view offers (a swipe card's answers): the first
 * [RNPressable] inside takes them as its own, as TalkBack focuses that button and not the view.
 */
val LocalRNInheritedActions = compositionLocalOf<List<CustomAccessibilityAction>> { emptyList() }

/** `pressable(content)`: any content as one accessible button, with `hit_slop` / `hit_shape`. */
@Composable
fun RNPressable(
    enabled: Boolean = true,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    hitSlop: Float = 0f,
    hitShape: RNHitShape = RNHitShape.Rect,
    pressedOpacity: Float = 0.4f,
    onLongPress: (() -> Unit)? = null,
    content: @Composable () -> Unit,
) {
    val dim = rememberRNPressDim(pressedOpacity)
    val inherited = LocalRNInheritedActions.current
    Box(
        modifier
            .rnPressSemantics(enabled, onClick, onLongPress)
            .then(if (inherited.isEmpty()) Modifier else Modifier.semantics { customActions = inherited })
            .rnTap(enabled, hitSlop, hitShape, dim.onPressedChange, onClick, onLongPress)
            // Read while drawing and multiplied into each draw (no offscreen copy): a press neither
            // recomposes the content nor re-renders a big view (a card with a picture blinked).
            .graphicsLayer {
                alpha = if (!enabled) 0.4f else dim.alpha
                compositingStrategy = CompositingStrategy.ModulateAlpha
            },
        propagateMinConstraints = true,
    ) {
        // Buttons inside this one do not take the actions again.
        if (inherited.isEmpty()) content() else CompositionLocalProvider(LocalRNInheritedActions provides emptyList()) { content() }
    }
}

/**
 * One accessible button: role, merged label, click action for TalkBack/Switch Access, disabled
 * state, keyboard focus and Enter/Space activation (touches are handled by [rnTap]).
 */
private fun Modifier.rnPressSemantics(enabled: Boolean, onClick: () -> Unit, onLongPress: (() -> Unit)? = null): Modifier =
    this.semantics(mergeDescendants = true) {
        role = Role.Button
        onClick { if (enabled) onClick(); enabled }
        if (onLongPress != null) onLongClick { if (enabled) onLongPress(); enabled }
        if (!enabled) disabled()
    }
        .onKeyEvent { e ->
            val activate = e.type == KeyEventType.KeyUp && (e.key == Key.Enter || e.key == Key.Spacebar || e.key == Key.NumPadEnter)
            if (enabled && activate) onClick()
            enabled && activate
        }
        .focusable(enabled)

/**
 * Root container of every generated screen: page background, safe areas (edge-to-edge is enforced
 * from targetSdk 35), content at the top start and filling the width.
 */
@Composable
fun RNRoot(backgroundImage: Int? = null, backgroundColor: androidx.compose.ui.graphics.Color? = null, content: @Composable () -> Unit) {
    val debugWidth = rnDebugWidth()
    // Light page → dark system bar icons and the reverse (edge-to-edge draws the bars over the page).
    val view = LocalView.current
    val activity = LocalContext.current.rnActivity()
    if (activity != null && !view.isInEditMode) {
        // Edge-to-edge on every API level (35+ enforces it anyway) with `adjustResize`: the window
        // then reports the keyboard as an IME inset on API 24+ too, and `safeDrawingPadding` below
        // keeps focused inputs and bottom content above the keyboard.
        DisposableEffect(activity) {
            (activity as? ComponentActivity)?.enableEdgeToEdge()
            @Suppress("DEPRECATION")
            activity.window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
            onDispose {}
        }
        SideEffect {
            WindowCompat.getInsetsController(activity.window, view).apply {
                isAppearanceLightStatusBars = !RNTheme.dark
                isAppearanceLightNavigationBars = !RNTheme.dark
            }
        }
    }
    Box(Modifier.fillMaxSize().background(backgroundColor ?: RNColor.page)) {
        // `ui.background_image(..)`: under the whole screen (system bars included), filling it.
        if (backgroundImage != null && backgroundImage != 0) {
            androidx.compose.foundation.Image(
                androidx.compose.ui.res.painterResource(backgroundImage),
                contentDescription = null,
                contentScale = androidx.compose.ui.layout.ContentScale.Crop,
                modifier = Modifier.matchParentSize(),
            )
        }
        Box(Modifier.fillMaxSize().safeDrawingPadding()) {
            Box(if (debugWidth != null) Modifier.width(debugWidth.dp) else Modifier.fillMaxWidth(), propagateMinConstraints = true) {
                content()
            }
        }
    }
}

/**
 * Debuggable builds: intent extra `rn-width` (dp) fixes the content width, so screens can be compared
 * with iOS on devices of different widths.
 */
@Composable
private fun rnDebugWidth(): Float? {
    val context = LocalContext.current
    if (context.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE == 0) return null
    return context.rnActivity()?.intent?.getStringExtra("rn-width")?.toFloatOrNull()
}

/** The activity behind a (possibly wrapped) context. */
fun android.content.Context.rnActivity(): Activity? {
    var c: android.content.Context? = this
    while (c is android.content.ContextWrapper) {
        if (c is Activity) return c
        c = c.baseContext
    }
    return null
}
