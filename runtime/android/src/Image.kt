package dev.realnative.runtime

import androidx.compose.foundation.Image
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.painter.ColorPainter
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import coil.compose.AsyncImage

enum class RNResize { COVER, CONTAIN, STRETCH }

private fun RNResize.scale() = when (this) {
    RNResize.COVER -> ContentScale.Crop
    RNResize.CONTAIN -> ContentScale.Fit
    RNResize.STRETCH -> ContentScale.FillBounds
}

/**
 * Images, as on iOS: bundled assets from `drawable-xxhdpi` (PNG at 3x: dp = pixels / 3),
 * remote ones with Coil (memory and disk cache). Decorative unless an accessibility label is set.
 */
@Composable
fun RNImage(asset: Int, modifier: Modifier = Modifier, resize: RNResize = RNResize.COVER, tint: Long? = null) {
    // `asset_image(&vm.name)` with an unknown name: its box, empty (as a missing image on iOS).
    if (asset == 0) {
        androidx.compose.foundation.layout.Box(modifier)
        return
    }
    Image(
        painterResource(asset), contentDescription = null, modifier = modifier.clipToBounds(),
        contentScale = resize.scale(), colorFilter = tint?.let { ColorFilter.tint(rnColor(it)) },
    )
}

@Composable
fun RNImage(url: String, modifier: Modifier = Modifier, resize: RNResize = RNResize.COVER, tint: Long? = null) {
    // Gray only until loaded (or on failure), as the iOS twin.
    val gray = ColorPainter(RNColor.disabled)
    AsyncImage(
        model = url, contentDescription = null, modifier = modifier.clipToBounds(),
        placeholder = gray, error = gray, fallback = gray,
        contentScale = resize.scale(), colorFilter = tint?.let { ColorFilter.tint(rnColor(it)) },
    )
}
