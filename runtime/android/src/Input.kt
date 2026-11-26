package dev.realnative.runtime

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextMotion
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt

enum class RNKeyboard { DEFAULT, EMAIL, NUMBER, DECIMAL, PHONE, URL }
enum class RNCapitalize { NONE, WORDS, SENTENCES, CHARACTERS }
enum class RNReturnKey { DEFAULT, DONE, GO, NEXT, SEARCH, SEND }

/**
 * Text field, drawn the same as on iOS: body text in a 1-dp bordered box with 8-dp
 * corners, 12 × 12 padding, at least 48 tall. The keyboard and editing are the system's.
 * The value belongs to app logic (see the iOS twin): edits go out through `onChange`; a value app
 * logic sets replaces the text; the field keeps its own copy while typing.
 */
@Composable
fun RNInput(
    value: String,
    modifier: Modifier = Modifier,
    placeholder: String? = null,
    onChange: ((String) -> Unit)? = null,
    onSubmit: (() -> Unit)? = null,
    onFocus: (() -> Unit)? = null,
    onBlur: (() -> Unit)? = null,
    keyboard: RNKeyboard = RNKeyboard.DEFAULT,
    capitalize: RNCapitalize = RNCapitalize.SENTENCES,
    autocorrect: Boolean? = null,
    returnKey: RNReturnKey = RNReturnKey.DEFAULT,
    secure: Boolean = false,
    multiline: Boolean = false,
    maxLength: Int? = null,
    enabled: Boolean = true,
    autoFocus: Boolean = false,
    /** A theme font instead of the body style. */
    font: RNFontSpec? = null,
    color: Long? = null,
    placeholderColor: Long? = null,
    /** No box of its own (border, background, padding, minimum height): styled by its container. */
    plain: Boolean = false,
) {
    var text by remember { mutableStateOf(value) }
    // Edits reported to app logic whose answer has not come back yet. While typing fast, answers to
    // earlier edits arrive after newer keystrokes: such an echo is skipped; any other value from app
    // logic (cleared after saving, reformatted) replaces the text.
    val sent = remember { mutableListOf<String>() }
    LaunchedEffect(value) {
        when {
            value == text -> sent.clear()
            value in sent -> repeat(sent.indexOf(value) + 1) { sent.removeAt(0) }
            else -> { sent.clear(); text = value }
        }
    }
    var focused by remember { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    if (autoFocus) LaunchedEffect(Unit) { focus.requestFocus() }

    val density = LocalDensity.current
    val k = density.fontScale
    val spec = font ?: RNTextStyle.BODY.spec
    val ts = with(density) {
        TextStyle(
            fontFamily = spec.fontFamily,
            fontWeight = FontWeight(spec.weight),
            fontSize = (spec.size * k).dp.toSp(),
            lineHeight = (spec.lineHeight * k).roundToInt().dp.toSp(),
            lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
            color = color?.let { rnColor(it) } ?: RNColor.text,
            textMotion = TextMotion.Animated,
        )
    }
    val shape = RoundedCornerShape(8.dp)
    BasicTextField(
        value = text,
        onValueChange = { new ->
            val t = if (maxLength != null && new.length > maxLength) new.take(maxLength) else new
            text = t
            if (t != value) {
                sent.add(t)
                onChange?.invoke(t)
            }
        },
        modifier = modifier
            .alpha(if (enabled) 1f else 0.5f)
            .focusRequester(focus)
            .onFocusChanged { f ->
                if (f.isFocused != focused) {
                    focused = f.isFocused
                    if (f.isFocused) onFocus?.invoke() else onBlur?.invoke()
                }
            },
        enabled = enabled,
        textStyle = ts,
        singleLine = !multiline,
        minLines = 1,
        visualTransformation = if (secure) PasswordVisualTransformation() else VisualTransformation.None,
        keyboardOptions = KeyboardOptions(
            capitalization = when (capitalize) {
                RNCapitalize.NONE -> KeyboardCapitalization.None
                RNCapitalize.WORDS -> KeyboardCapitalization.Words
                RNCapitalize.SENTENCES -> KeyboardCapitalization.Sentences
                RNCapitalize.CHARACTERS -> KeyboardCapitalization.Characters
            },
            autoCorrectEnabled = autocorrect,
            keyboardType = when {
                secure -> KeyboardType.Password
                else -> when (keyboard) {
                    RNKeyboard.DEFAULT -> KeyboardType.Text
                    RNKeyboard.EMAIL -> KeyboardType.Email
                    RNKeyboard.NUMBER -> KeyboardType.Number
                    RNKeyboard.DECIMAL -> KeyboardType.Decimal
                    RNKeyboard.PHONE -> KeyboardType.Phone
                    RNKeyboard.URL -> KeyboardType.Uri
                }
            },
            imeAction = when (returnKey) {
                RNReturnKey.DEFAULT -> if (multiline) ImeAction.Default else ImeAction.Done
                RNReturnKey.DONE -> ImeAction.Done
                RNReturnKey.GO -> ImeAction.Go
                RNReturnKey.NEXT -> ImeAction.Next
                RNReturnKey.SEARCH -> ImeAction.Search
                RNReturnKey.SEND -> ImeAction.Send
            },
        ),
        keyboardActions = KeyboardActions(onAny = { onSubmit?.invoke() }),
        cursorBrush = SolidColor(RNColor.accent),
        decorationBox = { inner ->
            val box = if (plain) Modifier.fillMaxWidth() else Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = 48.dp)
                .background(RNColor.inputBackground, shape)
                .border(BorderStroke(1.dp, if (focused) RNColor.accent else RNColor.border), shape)
                .padding(12.dp)
            Box(box, contentAlignment = if (multiline) Alignment.TopStart else Alignment.CenterStart) {
                val hint = placeholderColor?.let { rnColor(it) } ?: RNColor.placeholder
                if (text.isEmpty() && placeholder != null) BasicText(placeholder, style = ts.copy(color = hint))
                inner()
            }
        },
    )
}
