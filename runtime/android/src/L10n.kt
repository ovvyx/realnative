package dev.realnative.runtime

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection

/**
 * UI strings of the current locale (Locon, `locon`): loaded from app logic in one FFI call
 * at start and after the language changes; composables read them with a map lookup.
 */
object RNStrings {
    var locale by mutableStateOf("en")
        private set
    var rtl by mutableStateOf(false)
        private set
    var revision: ULong = 0u
        private set
    private var table by mutableStateOf<Map<String, String>>(emptyMap())

    fun set(locale: String, rtl: Boolean, revision: ULong, strings: Map<String, String>) {
        this.locale = locale
        this.rtl = rtl
        this.revision = revision
        table = strings
    }

    fun t(key: String): String = table[key] ?: key

    /**
     * The language the user chose in the app (`realnative_l10n::set_language`), kept across launches;
     * `null` follows the device.
     */
    var savedLanguage: String?
        get() = RNApp.prefs.getString("rn.language", null)
        set(value) = RNApp.prefs.edit().apply { if (value != null) putString("rn.language", value) else remove("rn.language") }.apply()

    /** The device's preferred languages, most preferred first. */
    fun deviceLanguages(): List<String> {
        val list = android.os.LocaleList.getDefault()
        return (0 until list.size()).map { list[it].toLanguageTag() }
    }
}

/** The string of a key (`realnative generate` resolved phrases to keys). */
fun rnT(key: String): String = RNStrings.t(key)

/** Writing direction of the app's current language. */
@Composable
fun RNLocale(content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalLayoutDirection provides if (RNStrings.rtl) LayoutDirection.Rtl else LayoutDirection.Ltr) {
        content()
    }
}

/**
 * Theme at the root: follows the system light/dark setting, and gives Material chrome (top app bar,
 * tab bar, dialogs, sheets) the theme's roles.
 */
@Composable
fun RNThemeRoot(content: @Composable () -> Unit) {
    val system = androidx.compose.foundation.isSystemInDarkTheme()
    RNTheme.dark = when (RNAppearance.scheme) {
        RNAppearance.LIGHT -> false
        RNAppearance.DARK -> true
        else -> system
    }
    // One structure whatever the scheme: switching branches would rebuild the whole app (and lose
    // navigation state). When the app overrides the system, resources (`-night` images) follow too.
    val context = androidx.compose.ui.platform.LocalContext.current
    val base = androidx.compose.ui.platform.LocalConfiguration.current
    val night = if (RNTheme.dark) android.content.res.Configuration.UI_MODE_NIGHT_YES else android.content.res.Configuration.UI_MODE_NIGHT_NO
    val config = androidx.compose.runtime.remember(base, night) {
        android.content.res.Configuration(base).apply {
            uiMode = (uiMode and android.content.res.Configuration.UI_MODE_NIGHT_MASK.inv()) or night
        }
    }
    val themed = androidx.compose.runtime.remember(context, config) {
        if (RNTheme.dark == system) context
        else android.view.ContextThemeWrapper(context, 0).apply { applyOverrideConfiguration(config) }
    }
    CompositionLocalProvider(
        androidx.compose.ui.platform.LocalContext provides themed,
        androidx.compose.ui.platform.LocalConfiguration provides if (RNTheme.dark == system) base else config,
    ) { RNMaterial(content) }
}

/**
 * The color scheme the app chose: system, light or dark, kept across
 * launches. Set by `ui.set_color_scheme(..)`.
 */
object RNAppearance {
    const val SYSTEM = 0
    const val LIGHT = 1
    const val DARK = 2

    var scheme by mutableStateOf(runCatching { RNApp.prefs.getInt("rn.colorScheme", SYSTEM) }.getOrDefault(SYSTEM))
        private set

    fun set(value: Int) {
        scheme = value
        RNApp.prefs.edit().putInt("rn.colorScheme", value).apply()
    }
}

@Composable
private fun RNMaterial(content: @Composable () -> Unit) {
    val base = if (RNTheme.dark) androidx.compose.material3.darkColorScheme() else androidx.compose.material3.lightColorScheme()
    val scheme = base.copy(
        primary = RNColor.primary,
        onPrimary = RNColor.onPrimary,
        background = RNColor.page,
        onBackground = RNColor.text,
        surface = RNColor.page,
        onSurface = RNColor.text,
        surfaceContainer = RNColor.page,
        surfaceContainerLow = RNColor.page,
        surfaceContainerHigh = RNColor.page,
        onSurfaceVariant = RNColor.onDisabled,
        secondaryContainer = RNColor.disabled,
    )
    androidx.compose.material3.MaterialTheme(colorScheme = scheme) { content() }
}
