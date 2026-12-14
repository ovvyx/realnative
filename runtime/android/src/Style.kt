// Text model, colors and box modifiers. Every value is explicit: no Material, no platform defaults (ADR-0009).
package dev.realnative.runtime

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.widthIn
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTag
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextMotion
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt

/** `rgb(0xRRGGBB)` from Rust, or a theme color with a dark variant (`RNTheme.TOKEN_BASE + index`). */
fun rnColor(rgb: Long): Color {
    if (rgb >= RNTheme.TOKEN_BASE) {
        RNTheme.color((rgb - RNTheme.TOKEN_BASE).toInt())?.let { return it }
    }
    return Color(0xFF000000 or rgb)
}

/**
 * The app's theme (ADR-0014): colors with dark variants, the colors of built-in components (roles)
 * and the built-in text styles. Installed once by the generated `RealNative.install`; `dark` follows
 * the system (set by the root composable) and is read during composition, so colors update.
 */
object RNTheme {
    const val TOKEN_BASE = 0x0100_0000L

    var dark by mutableStateOf(false)

    private var colors: List<Pair<Long, Long>> = emptyList()
    private val roles = mutableMapOf(
        "PAGE" to (0xFFFFFFL to 0x0B0F19L),
        "TEXT" to (0x111827L to 0xF3F4F6L),
        "PRIMARY" to (0x2563EBL to 0x3B82F6L),
        "ON_PRIMARY" to (0xFFFFFFL to 0xFFFFFFL),
        "DISABLED" to (0xE5E7EBL to 0x374151L),
        "ON_DISABLED" to (0x4B5563L to 0xD1D5DBL),
        "INPUT_BACKGROUND" to (0xFFFFFFL to 0x111827L),
        "BORDER" to (0x9CA3AFL to 0x6B7280L),
        "PLACEHOLDER" to (0x6B7280L to 0x9CA3AFL),
    )
    internal val textStyles = mutableMapOf<RNTextStyle, RNFontSpec>()

    fun install(colors: List<Pair<Long, Long>>, roles: Map<String, Pair<Long, Long>>, textStyles: Map<RNTextStyle, RNFontSpec>) {
        this.colors = colors
        this.roles.putAll(roles)
        this.textStyles.putAll(textStyles)
    }

    internal fun color(i: Int): Color? = colors.getOrNull(i)?.let { pick(it) }

    fun role(name: String): Color = pick(roles[name] ?: (0xFF00FFL to 0xFF00FFL))

    /** A theme value: `0xRRGGBB`, or with its alpha in the top byte (`rgba(..)`; 0 there: opaque). */
    private fun pick(p: Pair<Long, Long>): Color {
        val v = if (dark) p.second else p.first
        return Color(if (v and 0xFF000000L != 0L) v else 0xFF000000 or v)
    }
}

/** Colors of built-in components and chrome: the theme's roles (light and dark). */
object RNColor {
    val page get() = RNTheme.role("PAGE")
    val text get() = RNTheme.role("TEXT")
    val primary get() = RNTheme.role("PRIMARY")
    val onPrimary get() = RNTheme.role("ON_PRIMARY")
    /** Disabled controls use their own colors (not opacity): text stays readable (≥ 4.5:1). */
    val disabled get() = RNTheme.role("DISABLED")
    val onDisabled get() = RNTheme.role("ON_DISABLED")
    /** Text fields: background, border, focused border (= primary), placeholder. */
    val inputBackground get() = RNTheme.role("INPUT_BACKGROUND")
    val border get() = RNTheme.role("BORDER")
    val accent get() = primary
    val placeholder get() = RNTheme.role("PLACEHOLDER")
}

/**
 * A font: size and line height in dp (= points), weight 100–900, family from `assets/fonts`
 * (`null`: the system font, Roboto).
 */
data class RNFontSpec(val size: Float, val lineHeight: Float, val weight: Int, val family: String? = null) {
    val fontFamily: FontFamily get() = family?.let { RNFonts.families[it] } ?: FontFamily.Default
}

/** The app's font families (`assets/fonts`), installed at start by the generated code. */
object RNFonts {
    val families = mutableMapOf<String, FontFamily>()

    /** `files`: weight → font resource of one family. */
    fun install(family: String, files: Map<Int, Int>) {
        families[family] = FontFamily(files.map { (w, res) -> Font(res, FontWeight(w)) })
    }
}

/** Built-in text styles (redefinable by the theme). Size and line height in dp (= points on iOS). */
enum class RNTextStyle(private val default: RNFontSpec) {
    TITLE(RNFontSpec(24f, 30f, 700)),
    HEADLINE(RNFontSpec(17f, 24f, 600)),
    BODY(RNFontSpec(15f, 22f, 400)),
    CAPTION(RNFontSpec(13f, 18f, 400)),
    BUTTON(RNFontSpec(15f, 20f, 600));

    val spec: RNFontSpec get() = RNTheme.textStyles[this] ?: default
    val size: Float get() = spec.size
    val lineHeight: Float get() = spec.lineHeight
    val weight: FontWeight get() = FontWeight(spec.weight)
}

/**
 * Text with explicit metrics. One shared scale curve (spec §3.4): the factor is the system font
 * scale, applied to size and line height in dp, so iOS and Android grow alike. `TextMotion.Animated`
 * gives linear glyph advances like CoreText → same widths and line breaks as iOS (spike 6).
 */
@Composable
fun RNText(
    text: String,
    style: RNTextStyle = RNTextStyle.BODY,
    color: Color = RNColor.text,
    modifier: Modifier = Modifier,
    maxLines: Int = Int.MAX_VALUE,
    /** `adjusts_font_size_to_fit`: the smallest fraction of the font size it may shrink to (1: off). */
    minimumScale: Float = 1f,
    uppercase: Boolean = false,
    letterSpacing: Float = 0f,
    markdown: Boolean = false,
    textAlign: androidx.compose.ui.text.style.TextAlign = androidx.compose.ui.text.style.TextAlign.Start,
    underline: Boolean = false,
    strikethrough: Boolean = false,
) = RNText(text, style.spec, color, modifier, maxLines, minimumScale, uppercase, letterSpacing, markdown, textAlign, underline, strikethrough)

/** Text in a theme font. */
@Composable
fun RNText(
    text: String,
    font: RNFontSpec,
    color: Color = RNColor.text,
    modifier: Modifier = Modifier,
    maxLines: Int = Int.MAX_VALUE,
    /** `adjusts_font_size_to_fit`: the smallest fraction of the font size it may shrink to (1: off). */
    minimumScale: Float = 1f,
    uppercase: Boolean = false,
    letterSpacing: Float = 0f,
    markdown: Boolean = false,
    textAlign: androidx.compose.ui.text.style.TextAlign = androidx.compose.ui.text.style.TextAlign.Start,
    underline: Boolean = false,
    strikethrough: Boolean = false,
) {
    val style = font
    val density = LocalDensity.current
    val k = density.fontScale
    val ts = with(density) {
        TextStyle(
            fontFamily = style.fontFamily,
            fontWeight = FontWeight(style.weight),
            fontSize = (style.size * k).dp.toSp(),
            lineHeight = (style.lineHeight * k).roundToInt().dp.toSp(),
            lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
            color = color,
            textMotion = TextMotion.Animated,
            letterSpacing = letterSpacing.dp.toSp(),
            textAlign = textAlign,
            textDecoration = androidx.compose.ui.text.style.TextDecoration.combine(
                listOfNotNull(
                    androidx.compose.ui.text.style.TextDecoration.Underline.takeIf { underline },
                    androidx.compose.ui.text.style.TextDecoration.LineThrough.takeIf { strikethrough },
                ),
            ),
        )
    }
    val shown = if (uppercase) text.uppercase(androidx.compose.ui.text.intl.Locale.current.platformLocale) else text
    val overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis
    // The font steps down (to `minimumScale` of its size) until the text fits its lines and width.
    val autoSize = if (minimumScale < 1f) with(density) {
        androidx.compose.foundation.text.TextAutoSize.StepBased(
            minFontSize = (style.size * k * minimumScale).dp.toSp(),
            maxFontSize = (style.size * k).dp.toSp(),
            stepSize = 0.5.dp.toSp(),
        )
    } else null
    if (markdown) BasicText(rnMarkdown(shown), modifier, style = ts, maxLines = maxLines, overflow = overflow, autoSize = autoSize)
    else BasicText(shown, modifier, style = ts, maxLines = maxLines, overflow = overflow, autoSize = autoSize)
}

/** Box modifiers in one fixed order: explicit size → background (fills the padded box) → padding. */
/** A shadow: color, opacity, blur radius and offset in dp. */
data class RNShadow(val color: Long, val opacity: Float, val radius: Float, val x: Float, val y: Float)

/** Linear gradient background: top → bottom, or start → end. */
data class RNGradient(val from: Long, val to: Long, val horizontal: Boolean)

/** `corner_radii(..)`: each corner's radius (dp). */
data class RNCorners(val topLeft: Float, val topRight: Float, val bottomRight: Float, val bottomLeft: Float)

/**
 * Box modifiers in one fixed order, outside in (the Swift twin applies the same layers): offset →
 * margin → opacity → shadow → size (explicit, min/max, aspect ratio) → clip → background (color or
 * gradient) → border → padding. Margin is outside the background (ADR-0009).
 */
fun Modifier.rnBox(
    paddingH: Float = 0f,
    paddingV: Float = 0f,
    width: Float? = null,
    height: Float? = null,
    background: Long? = null,
    cornerRadius: Float = 0f,
    corners: RNCorners? = null,
    minWidth: Float? = null,
    maxWidth: Float? = null,
    minHeight: Float? = null,
    maxHeight: Float? = null,
    aspectRatio: Float? = null,
    borderWidth: Float = 0f,
    borderColor: Long = 0,
    clip: Boolean = false,
    opacity: Float = 1f,
    shadow: RNShadow? = null,
    gradient: RNGradient? = null,
    marginH: Float = 0f,
    marginV: Float = 0f,
    offsetX: Float = 0f,
    offsetY: Float = 0f,
): Modifier {
    var m = this
    val shape = corners?.let { RoundedCornerShape(it.topLeft.dp, it.topRight.dp, it.bottomRight.dp, it.bottomLeft.dp) }
        ?: RoundedCornerShape(cornerRadius.dp)
    if (offsetX != 0f || offsetY != 0f) m = m.offset(offsetX.dp, offsetY.dp)
    // The flex parent sees the size including the margin.
    if (width != null || height != null) m = m.rnFixedSize(width?.plus(2 * marginH), height?.plus(2 * marginV))
    if (marginH != 0f || marginV != 0f) m = m.padding(horizontal = marginH.dp, vertical = marginV.dp)
    if (opacity < 1f) m = m.alpha(opacity)
    if (shadow != null) {
        m = m.dropShadow(
            shape,
            androidx.compose.ui.graphics.shadow.Shadow(
                radius = shadow.radius.dp,
                color = rnColor(shadow.color),
                offset = DpOffset(shadow.x.dp, shadow.y.dp),
                alpha = shadow.opacity,
            ),
        )
    }
    if (width != null) m = m.width(width.dp)
    if (height != null) m = m.height(height.dp)
    if (minWidth != null || maxWidth != null) m = m.widthIn(min = minWidth?.dp ?: Dp.Unspecified, max = maxWidth?.dp ?: Dp.Unspecified)
    if (minHeight != null || maxHeight != null) m = m.heightIn(min = minHeight?.dp ?: Dp.Unspecified, max = maxHeight?.dp ?: Dp.Unspecified)
    if (aspectRatio != null) m = m.aspectRatio(aspectRatio)
    if (clip) m = m.clip(shape)
    if (gradient != null) {
        val colors = listOf(rnColor(gradient.from), rnColor(gradient.to))
        m = m.background(if (gradient.horizontal) Brush.horizontalGradient(colors) else Brush.verticalGradient(colors), shape)
    } else if (background != null) {
        m = m.background(rnColor(background), shape)
    }
    if (borderWidth > 0f) m = m.border(borderWidth.dp, rnColor(borderColor), shape)
    return m.padding(horizontal = paddingH.dp, vertical = paddingV.dp)
}

/** `test_id(..)` from Rust: what UI tests find the view by (`testTag`). */
fun Modifier.rnTestId(id: String): Modifier = this.semantics { testTag = id }

/** `accessibility_label` / `accessibility_hidden` / `heading` from Rust. */
fun Modifier.rnAccessibility(label: String? = null, hidden: Boolean = false, heading: Boolean = false): Modifier = when {
    hidden -> this.clearAndSetSemantics {}
    label != null || heading -> this.semantics {
        if (label != null) contentDescription = label
        if (heading) heading()
    }
    else -> this
}

/** `**bold**` and `*italic*` (inline emphasis only), the subset `.markdown()` texts use. */
fun rnMarkdown(text: String): androidx.compose.ui.text.AnnotatedString =
    androidx.compose.ui.text.buildAnnotatedString {
        var i = 0
        var bold = false
        var italic = false
        while (i < text.length) {
            when {
                text.startsWith("**", i) -> { bold = !bold; i += 2 }
                text[i] == '*' -> { italic = !italic; i += 1 }
                else -> {
                    val style = androidx.compose.ui.text.SpanStyle(
                        fontWeight = if (bold) FontWeight.Bold else null,
                        fontStyle = if (italic) androidx.compose.ui.text.font.FontStyle.Italic else null,
                    )
                    pushStyle(style); append(text[i]); pop()
                    i += 1
                }
            }
        }
    }

/** `.enabled(..)` on a view: the controls inside take input (`false` inside a disabled view). */
val LocalRNEnabled = androidx.compose.runtime.compositionLocalOf { true }

/** `.tint(..)` on a view: the accent color of the controls inside; `null`: the theme's primary. */
val LocalRNTint = androidx.compose.runtime.compositionLocalOf<Color?> { null }
