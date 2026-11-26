package dev.realnative.examples.tasks

import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.font.createFontFamilyResolver
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.sp
import androidx.core.content.res.ResourcesCompat
import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.realnative.runtime.Inter
import dev.realnative.runtime.RNFonts
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** The app's font family (`assets/fonts/NotoSerif-*.ttf`) is bundled, installed and renders. */
@RunWith(AndroidJUnit4::class)
class FontUiTest {
    @get:Rule val rule = createAndroidComposeRule<MainActivity>()

    @Test fun appFamilyIsInstalledAndRenders() {
        val ctx = rule.activity
        assertNotNull(ResourcesCompat.getFont(ctx, dev.realnative.examples.tasks.ui.R.font.rn_notoserif_400))
        assertNotNull(ResourcesCompat.getFont(ctx, dev.realnative.examples.tasks.ui.R.font.rn_notoserif_700))
        val serif = RNFonts.families["NotoSerif"]
        assertNotNull("installed at start", serif)
        // Rendered with the family, the same text has another width than with Inter.
        val measurer = TextMeasurer(createFontFamilyResolver(ctx), Density(ctx), LayoutDirection.Ltr)
        fun width(f: androidx.compose.ui.text.font.FontFamily) = measurer
            .measure("2 projects", TextStyle(fontFamily = f, fontWeight = FontWeight.Bold, fontSize = 17.sp)).size.width
        val (a, b) = width(serif!!) to width(Inter)
        assertTrue("serif $a px vs Inter $b px", a != b)
    }
}
