// Adapter: Pdf contract → PDFium (io.legere:pdfiumandroid) pages drawn in Compose. App logic's options,
// page moves and searches reach the `pdf_view` on screen through `PdfHub`; its loading, page changes,
// zoom, taps and links go back as events. No logic: values in, events out.
package dev.realnative.nm.pdf

import android.content.Context
import android.graphics.Bitmap
import android.graphics.RectF
import android.os.Build
import android.os.ParcelFileDescriptor
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.requiredHeight
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.foundation.pager.VerticalPager
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import io.legere.pdfiumandroid.PdfDocument
import io.legere.pdfiumandroid.PdfDocument.Bookmark
import io.legere.pdfiumandroid.PdfPasswordException
import io.legere.pdfiumandroid.PdfiumCore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException
import java.util.UUID
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sqrt
import uniffi.pdf.FitPolicy
import uniffi.pdf.OutlineItem
import uniffi.pdf.Pdf
import uniffi.pdf.PdfEvent
import uniffi.pdf.PdfException
import uniffi.pdf.PdfOptions
import uniffi.pdf.SearchMatch

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberPdf(): Pdf {
    val context = LocalContext.current.applicationContext
    return remember { PdfiumAdapter(context) }
}

class PdfiumAdapter internal constructor(private val context: Context) : Pdf {
    override suspend fun nextEvent(): PdfEvent = PdfHub.events.receive()

    override suspend fun setOptions(view: String, options: PdfOptions) = withContext(Dispatchers.Main) {
        PdfHub.options[view] = options
    }

    override suspend fun goToPage(view: String, page: UInt, animated: Boolean) = withContext(Dispatchers.Main) {
        PdfHub.ask(view, PdfCommand.Page(page.toInt(), animated))
    }

    override suspend fun setScale(view: String, scale: Double) = withContext(Dispatchers.Main) {
        PdfHub.ask(view, PdfCommand.Scale(scale.toFloat()))
    }

    override suspend fun search(view: String, text: String): List<SearchMatch> = viewer(view).search(text)

    override suspend fun showMatch(view: String, index: UInt) {
        val v = viewer(view)
        withContext(Dispatchers.Main) { v.showMatch(index.toInt()) }
    }

    override suspend fun renderPage(path: String, page: UInt, width: UInt, password: String?): String = withContext(Dispatchers.IO) {
        PdfFiles.open(PdfHub.core(context), path, password).use { doc ->
            val count = doc.getPageCount()
            if (page.toInt() !in 1..count) throw PdfException.Platform("no page $page (the document has $count)")
            val size = PdfFiles.size(doc, page.toInt() - 1)
            val w = width.toInt().coerceAtLeast(1)
            val h = (w.toDouble() * size.height / size.width.coerceAtLeast(1f)).roundToInt().coerceAtLeast(1)
            val bitmap = PdfHub.render(doc, page.toInt() - 1, w, h, null, annotations = true, exact = true)
            val f = File(context.cacheDir, "pdf-page-${UUID.randomUUID()}.png")
            f.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            f.absolutePath
        }
    }

    private suspend fun viewer(view: String): PdfViewer =
        withContext(Dispatchers.Main) { PdfHub.views[view] } ?: throw PdfException.Platform("view $view is not on screen")
}

internal sealed interface PdfCommand {
    data class Page(val page: Int, val animated: Boolean) : PdfCommand
    data class Scale(val scale: Float) : PdfCommand
}

/** `PdfOptions::default()` of the contract until app logic sets options. */
internal val DEFAULT_OPTIONS = PdfOptions(
    password = null, page = 1u, scale = 1.0, minScale = 1.0, maxScale = 3.0, fitPolicy = FitPolicy.BOTH,
    horizontal = false, paging = false, rightToLeft = false, singlePage = false, spacing = 10.0,
    showsHorizontalScrollIndicator = true, showsVerticalScrollIndicator = true, doubleTapZoom = true,
    renderAnnotations = true, antialiasing = true, showsActivityIndicator = true, background = null,
)

/** What app logic set for each view (by id), the views on screen, and the events of all views. */
object PdfHub {
    internal val events = Channel<PdfEvent>(Channel.UNLIMITED)
    internal val options = mutableStateMapOf<String, PdfOptions>()
    /** The last move asked for each view, with a number that grows with each. */
    internal val commands = mutableStateMapOf<String, Pair<Int, PdfCommand>>()
    internal val views = mutableMapOf<String, PdfViewer>()
    private var core: PdfiumCore? = null
    private val rendering = Mutex()

    @Synchronized
    internal fun core(context: Context): PdfiumCore = core ?: PdfiumCore(context).also { core = it }

    internal fun send(e: PdfEvent) {
        events.trySend(e)
    }

    internal fun ask(view: String, c: PdfCommand) {
        commands[view] = ((commands[view]?.first ?: 0) + 1) to c
    }

    /**
     * Page `index` drawn `w`×`h` pixels; with `clip`, only that part of it (a bitmap of the clip's size).
     */
    internal suspend fun render(
        doc: PdfDocument, index: Int, w: Int, h: Int, clip: IntRect?, annotations: Boolean, exact: Boolean = false,
    ): Bitmap = withContext(Dispatchers.IO) {
        rendering.withLock {
            val bw = (clip?.width ?: w).coerceAtLeast(1)
            val bh = (clip?.height ?: h).coerceAtLeast(1)
            // Before Android 8 pixels live in the app's heap, which can be small: unless the size is
            // asked for exactly, a bitmap keeps to a share of it, and running out anyway means one
            // more try at half the resolution. The view draws pages at their size, stretching these.
            var f = 1.0
            if (!exact && Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
                val budget = Runtime.getRuntime().maxMemory() / 8.0
                val bytes = bw * bh * 4.0
                if (bytes > budget) f = sqrt(budget / bytes)
            }
            fun draw(f: Double): Bitmap {
                val bitmap = Bitmap.createBitmap((bw * f).roundToInt().coerceAtLeast(1), (bh * f).roundToInt().coerceAtLeast(1), Bitmap.Config.ARGB_8888)
                doc.openPage(index).use { page ->
                    page.renderPageBitmap(
                        bitmap, -((clip?.left ?: 0) * f).roundToInt(), -((clip?.top ?: 0) * f).roundToInt(),
                        (w * f).roundToInt(), (h * f).roundToInt(), renderAnnot = annotations,
                        canvasColor = WHITE, pageBackgroundColor = WHITE,
                    )
                }
                return bitmap
            }
            try {
                draw(f)
            } catch (e: OutOfMemoryError) {
                if (exact) throw PdfException.Platform("not enough memory for a $bw × $bh bitmap")
                System.gc()
                draw(f / 2)
            }
        }
    }

    private const val WHITE = 0xFFFFFFFF.toInt()
}

internal object PdfFiles {
    fun open(core: PdfiumCore, path: String, password: String?): PdfDocument {
        val f = File(path)
        if (!f.isFile) throw PdfException.NotFound(path)
        val fd = ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY)
        return try {
            core.newDocument(fd, password)
        } catch (e: PdfPasswordException) {
            fd.close()
            throw PdfException.PasswordRequired()
        } catch (e: IOException) {
            fd.close()
            throw PdfException.Invalid(e.message ?: "$path is not a PDF")
        }
    }

    /** The size of page `index` in points. */
    fun size(doc: PdfDocument, index: Int): Size =
        doc.openPage(index).use { Size(it.getPageWidthPoint().toFloat(), it.getPageHeightPoint().toFloat()) }
}

/**
 * The links of a page: bounds in page points, the page they lead to (from 0) or their URI.
 *
 * pdfiumandroid 1.0.32 is the last release whose pdfium loads on Android 7 (later ones need
 * `strtof_l`, Android 8+), and its `PdfPage.getPageLinks()` drops every link with a valid
 * rectangle (its size check is inverted). The JNI calls behind it work, and the library exposes
 * them as public static accessors on `PdfPage`: this calls those, with the check the right way
 * round. The version is pinned in build.gradle.kts; a missing accessor means no links, not a crash.
 */
internal object PdfLinks {
    private val page = io.legere.pdfiumandroid.PdfPage::class.java
    private val links = runCatching { page.getMethod("access\$nativeGetPageLinks", Long::class.java) }.getOrNull()
    private val dest = runCatching { page.getMethod("access\$nativeGetDestPageIndex", Long::class.java, Long::class.java) }.getOrNull()
    private val uri = runCatching { page.getMethod("access\$nativeGetLinkURI", Long::class.java, Long::class.java) }.getOrNull()
    private val rect = runCatching { page.getMethod("access\$nativeGetLinkRect", Long::class.java, Long::class.java) }.getOrNull()

    fun of(doc: PdfDocument, p: io.legere.pdfiumandroid.PdfPage): List<Triple<RectF, Int?, String?>> {
        val links = links ?: return emptyList()
        val dest = dest ?: return emptyList()
        val uri = uri ?: return emptyList()
        val rect = rect ?: return emptyList()
        return runCatching {
            synchronized(PdfiumCore.lock) {
                (links.invoke(null, p.pagePtr) as LongArray).toList().mapNotNull { link ->
                    val r = rect.invoke(null, doc.mNativeDocPtr, link) as? FloatArray
                    // pdfium reports "no destination" as -1 and "no URI" as null or empty.
                    val to = (dest.invoke(null, doc.mNativeDocPtr, link) as Int).takeIf { it >= 0 }
                    val address = (uri.invoke(null, doc.mNativeDocPtr, link) as String?)?.takeIf { it.isNotEmpty() }
                    if (r == null || r.size != 4 || (to == null && address == null)) null
                    else Triple(RectF(r[0], r[1], r[2], r[3]), to, address)
                }
            }
        }.getOrDefault(emptyList())
    }
}

/** A search match: its page (from 0) and its rectangles as shares of the page's size. */
internal class Match(val page: Int, val rects: List<Rect>)

/** A move of the view to a place on a page: `y` a share of its height. */
internal class Target(val page: Int, val y: Float, val animated: Boolean)

/** One `pdf_view` on screen: its document and what the user sees of it. */
class PdfViewer internal constructor(internal val id: String, private val context: Context) {
    internal var doc by mutableStateOf<PdfDocument?>(null)
    /** Page sizes in points. */
    internal var sizes by mutableStateOf<List<Size>>(emptyList())
    internal var loading by mutableStateOf(false)
    internal var matches by mutableStateOf<List<Match>>(emptyList())
    internal var current by mutableStateOf(-1)
    internal var target by mutableStateOf<Target?>(null)
    /** The zoom: 1 is the page fitted. */
    internal var scale by mutableFloatStateOf(1f)
    private var openedPath: String? = null
    private var openedPassword: String? = null

    internal suspend fun open(path: String, password: String?) {
        if (doc != null && path == openedPath) return
        close()
        openedPath = path
        openedPassword = password
        loading = true
        val opened = withContext(Dispatchers.IO) {
            runCatching {
                val d = PdfFiles.open(PdfHub.core(context), path, password)
                val title = runCatching { d.getDocumentMeta().title }.getOrNull() ?: ""
                Triple(d, (0 until d.getPageCount()).map { PdfFiles.size(d, it) }, title to outline(d.getTableOfContents(), 0))
            }
        }
        if (path != openedPath) {
            opened.getOrNull()?.first?.close()
            return
        }
        loading = false
        opened.onSuccess { (d, s, info) ->
            doc = d
            sizes = s
            val first = s.firstOrNull() ?: Size(0f, 0f)
            PdfHub.send(PdfEvent.Loaded(id, s.size.toUInt(), first.width.toDouble(), first.height.toDouble(), info.first, info.second))
        }.onFailure { e ->
            PdfHub.send(
                when (e) {
                    is PdfException.PasswordRequired -> PdfEvent.PasswordRequired(id, password != null)
                    is PdfException.NotFound -> PdfEvent.Failed(id, "no file at $path")
                    else -> PdfEvent.Failed(id, e.message ?: "$path is not a PDF")
                },
            )
        }
    }

    internal fun needsPassword(password: String?) = doc == null && password != openedPassword

    private fun outline(items: List<Bookmark>, level: Int): List<OutlineItem> = items.flatMap { b ->
        listOf(OutlineItem(b.title ?: "", (b.pageIdx + 1).toUInt(), level.toUInt())) + outline(b.children, level + 1)
    }

    internal fun close() {
        doc?.close()
        doc = null
        sizes = emptyList()
        matches = emptyList()
        current = -1
        openedPath = null
    }

    /** The links of page `index` as rectangles in a `w`×`h` rendering, with their page (from 0) or URI. */
    internal suspend fun links(index: Int, w: Int, h: Int): List<Triple<android.graphics.Rect, Int?, String?>> {
        val d = doc ?: return emptyList()
        return withContext(Dispatchers.IO) {
            d.openPage(index).use { p ->
                PdfLinks.of(d, p).map { (bounds, dest, uri) ->
                    // Device rectangles come with top and bottom in PDF order: sort them.
                    val r = p.mapRectToDevice(0, 0, w, h, 0, bounds)
                    Triple(android.graphics.Rect(min(r.left, r.right), min(r.top, r.bottom), max(r.left, r.right), max(r.top, r.bottom)), dest, uri)
                }
            }
        }
    }

    internal suspend fun search(text: String): List<SearchMatch> {
        val d = withContext(Dispatchers.Main) { doc } ?: return emptyList()
        val pageSizes = withContext(Dispatchers.Main) { sizes }
        val found = withContext(Dispatchers.IO) {
            val out = mutableListOf<Match>()
            if (text.isEmpty()) return@withContext out
            for (i in pageSizes.indices) {
                // A large rendering, for the rectangles' precision.
                val w = (pageSizes[i].width * 10).roundToInt().coerceAtLeast(1)
                val h = (pageSizes[i].height * 10).roundToInt().coerceAtLeast(1)
                d.openPage(i)?.use { page ->
                    page.openTextPage().use { t ->
                        t.findStart(text, emptySet(), 0)?.use { r ->
                            while (r.findNext()) {
                                val start = r.getSchResultIndex()
                                val n = r.getSchCount()
                                val rects = (0 until t.textPageCountRects(start, n)).mapNotNull { t.textPageGetRect(it) }.map { pr ->
                                    val dr = page.mapRectToDevice(0, 0, w, h, 0, pr)
                                    Rect(
                                        min(dr.left, dr.right).toFloat() / w, min(dr.top, dr.bottom).toFloat() / h,
                                        max(dr.left, dr.right).toFloat() / w, max(dr.top, dr.bottom).toFloat() / h,
                                    )
                                }
                                out += Match(i, rects)
                            }
                        }
                    }
                }
            }
            out
        }
        withContext(Dispatchers.Main) {
            matches = found
            current = -1
            if (found.isNotEmpty()) showMatch(0)
        }
        return found.map { SearchMatch((it.page + 1).toUInt()) }
    }

    internal fun showMatch(i: Int) {
        val m = matches.getOrNull(i) ?: return
        current = i
        target = Target(m.page, m.rects.firstOrNull()?.top ?: 0f, animated = true)
    }
}

/** The `pdf_view(id, path)` on Android: PDFium pages, scrolled and zoomed in Compose. */
@Composable
fun RNPdf(id: String, path: String, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val options = PdfHub.options[id] ?: DEFAULT_OPTIONS
    val viewer = remember(id) { PdfViewer(id, context.applicationContext) }
    DisposableEffect(viewer) {
        PdfHub.views[id] = viewer
        onDispose {
            if (PdfHub.views[id] === viewer) PdfHub.views.remove(id)
            viewer.close()
        }
    }
    // A new path opens it; a new password retries a document that did not open.
    val retry = if (viewer.needsPassword(options.password)) options.password else null
    LaunchedEffect(path, retry) { viewer.open(path, options.password) }

    val dark = isSystemInDarkTheme()
    val background = options.background?.let { Color(it.toInt()) } ?: if (dark) Color(0xFF1C1C1E) else Color(0xFFF2F2F7)
    BoxWithConstraints(modifier.background(background).clipToBounds()) {
        val doc = viewer.doc
        val sizes = viewer.sizes
        if (doc == null || sizes.isEmpty()) {
            if (viewer.loading && options.showsActivityIndicator) Spinner(Modifier.align(Alignment.Center))
            return@BoxWithConstraints
        }
        androidx.compose.runtime.key(doc) { Pages(viewer, options, sizes, constraints.maxWidth.toFloat(), constraints.maxHeight.toFloat()) }
    }
}

@Composable
private fun Pages(viewer: PdfViewer, o: PdfOptions, sizes: List<Size>, vw: Float, vh: Float) {
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()
    val spacing = with(density) { o.spacing.dp.toPx() }
    val count = if (o.singlePage) 1 else sizes.size
    val paged = o.paging || o.singlePage
    val first = (o.page.toInt() - 1).coerceIn(0, sizes.size - 1).let { if (o.singlePage) 0 else it }
    // The first page fitted as `fit_policy` says (the platform's page-break space on the scrolled axis).
    val ref = sizes[0]
    val along = if (paged) 0f else spacing
    val fitW = (vw - if (o.horizontal) along else 0f) / ref.width.coerceAtLeast(1f)
    val fitH = (vh - if (o.horizontal) 0f else along) / ref.height.coerceAtLeast(1f)
    val fit = when (o.fitPolicy) {
        FitPolicy.WIDTH -> fitW
        FitPolicy.HEIGHT -> fitH
        FitPolicy.BOTH -> min(fitW, fitH)
    }
    val minScale = o.minScale.toFloat()
    val maxScale = o.maxScale.toFloat()
    remember(viewer.doc) { viewer.scale = o.scale.toFloat().coerceIn(minScale, maxScale) }
    val k = fit * viewer.scale

    // The page in view; a layout change starts its list or pager there.
    val shown = remember { intArrayOf(first) }
    val pageCount by rememberUpdatedState(count)
    val list = remember(paged, o.horizontal) { LazyListState(shown[0]) }
    val pager = remember(paged, o.horizontal, o.singlePage) { PagerState(if (o.singlePage) 0 else shown[0]) { pageCount } }
    val cross = rememberScrollState()
    val pageH = rememberScrollState()
    val pageV = rememberScrollState()
    var origin by remember { mutableStateOf(Offset.Zero) }

    // Zooms to `to` around the viewport point `c`, keeping what is under it there.
    fun zoom(to: Float, c: Offset) {
        val old = viewer.scale
        val new = to.coerceIn(minScale, maxScale)
        if (new == old) return
        val f = new / old
        val main = if (o.horizontal) c.x else c.y
        val side = if (o.horizontal) c.y else c.x
        val index = list.firstVisibleItemIndex
        val into = list.firstVisibleItemScrollOffset
        viewer.scale = new
        scope.launch {
            withFrameNanos { }
            if (paged) {
                pageH.scrollTo(((pageH.value + c.x) * f - c.x).roundToInt())
                pageV.scrollTo(((pageV.value + c.y) * f - c.y).roundToInt())
            } else {
                cross.scrollTo(((cross.value + side) * f - side).roundToInt())
                list.scrollToItem(index, 0)
                list.scrollBy((into + main) * f - main)
            }
        }
    }

    // Two fingers zoom; one finger is left to the scrolling.
    val pinch = Modifier.pointerInput(minScale, maxScale) {
        awaitEachGesture {
            awaitFirstDown(requireUnconsumed = false)
            do {
                val e = awaitPointerEvent(PointerEventPass.Initial)
                if (e.changes.count { it.pressed } >= 2) {
                    val z = e.calculateZoom()
                    if (z != 1f) zoom(viewer.scale * z, e.calculateCentroid())
                    e.changes.forEach { it.consume() }
                }
            } while (e.changes.any { it.pressed })
        }
    }

    val onDoubleTap: ((Offset) -> Unit)? = if (o.doubleTapZoom) { at ->
        val s = viewer.scale
        zoom(if (s < 1.99f) min(2f, maxScale) else if (s < maxScale - 0.01f) maxScale else max(1f, minScale), at - origin)
    } else null

    val filter = if (o.antialiasing) FilterQuality.High else FilterQuality.None
    val box = Modifier.fillMaxSize().onGloballyPositioned { origin = it.boundsInWindow().topLeft }
    if (paged) {
        val page: @Composable (Int) -> Unit = { i ->
            val s = sizes[i]
            val w = (s.width * k).roundToInt()
            val h = (s.height * k).roundToInt()
            // Only a zoomed page scrolls inside; the pager is still then, so this never changes mid-swipe.
            val zoomed = i == pager.currentPage && viewer.scale > 1.01f
            Box(
                Modifier.fillMaxSize()
                    .then(if (zoomed) Modifier.horizontalScroll(pageH).verticalScroll(pageV) else Modifier),
            ) {
                Box(Modifier.size(with(density) { max(vw, w.toFloat()).toDp() }, with(density) { max(vh, h.toFloat()).toDp() }), contentAlignment = Alignment.Center) {
                    PageImage(viewer, i, w, h, fit, o, filter, vw, vh, onDoubleTap)
                }
            }
        }
        val scroll = !o.singlePage && viewer.scale <= 1.01f
        val gap = if (o.singlePage) 0.dp else o.spacing.dp
        if (o.horizontal) {
            HorizontalPager(pager, box.then(pinch), pageSpacing = gap, reverseLayout = o.rightToLeft, userScrollEnabled = scroll) { page(it) }
        } else {
            VerticalPager(pager, box.then(pinch), pageSpacing = gap, userScrollEnabled = scroll) { page(it) }
        }
        LaunchedEffect(pager.currentPage) {
            // A new page starts fitted.
            if (viewer.scale > 1.01f) viewer.scale = 1f.coerceIn(minScale, maxScale)
            pageH.scrollTo(0)
            pageV.scrollTo(0)
        }
    } else {
        val widest = sizes.maxOf { if (o.horizontal) it.height else it.width } * k
        val crossSize = max(if (o.horizontal) vh else vw, widest).roundToInt()
        val half = with(density) { (spacing / 2).toDp() }
        val arrangement = with(density) { spacing.toDp() }
        if (o.horizontal) {
            Box(box.then(pinch).verticalScroll(cross)) {
                LazyRow(
                    state = list,
                    modifier = Modifier.requiredHeight(with(density) { crossSize.toDp() }).fillMaxWidth(),
                    contentPadding = PaddingValues(horizontal = half),
                    horizontalArrangement = Arrangement.spacedBy(arrangement),
                    verticalAlignment = Alignment.CenterVertically,
                    reverseLayout = o.rightToLeft,
                ) {
                    items(count) { i -> PageImage(viewer, i, (sizes[i].width * k).roundToInt(), (sizes[i].height * k).roundToInt(), fit, o, filter, vw, vh, onDoubleTap) }
                }
            }
        } else {
            Box(box.then(pinch).horizontalScroll(cross)) {
                LazyColumn(
                    state = list,
                    modifier = Modifier.requiredWidth(with(density) { crossSize.toDp() }).fillMaxHeight(),
                    contentPadding = PaddingValues(vertical = half),
                    verticalArrangement = Arrangement.spacedBy(arrangement),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    items(count) { i -> PageImage(viewer, i, (sizes[i].width * k).roundToInt(), (sizes[i].height * k).roundToInt(), fit, o, filter, vw, vh, onDoubleTap) }
                }
            }
        }
        Indicators(list, cross, o, vw, vh)
    }

    // The page mostly in view.
    LaunchedEffect(viewer.doc, paged, list, pager) {
        snapshotFlow {
            if (paged) pager.currentPage
            else {
                val info = list.layoutInfo
                val middle = (info.viewportStartOffset + info.viewportEndOffset) / 2
                info.visibleItemsInfo.firstOrNull { it.offset <= middle && it.offset + it.size >= middle }?.index ?: list.firstVisibleItemIndex
            }
        }.distinctUntilChanged().collect {
            shown[0] = it
            PdfHub.send(PdfEvent.PageChanged(viewer.id, (it + 1).toUInt(), sizes.size.toUInt()))
        }
    }
    LaunchedEffect(viewer.doc) {
        var reported = viewer.scale
        snapshotFlow { viewer.scale }.collectLatest {
            delay(150)
            if (kotlin.math.abs(it - reported) > 0.001f) {
                reported = it
                PdfHub.send(PdfEvent.ScaleChanged(viewer.id, it.toDouble()))
            }
        }
    }
    // Moves app logic asked for, and search matches to show.
    val command = PdfHub.commands[viewer.id]
    LaunchedEffect(command?.first) {
        when (val c = command?.second ?: return@LaunchedEffect) {
            is PdfCommand.Page -> if (!o.singlePage) {
                val p = (c.page - 1).coerceIn(0, sizes.size - 1)
                if (paged) {
                    if (c.animated) pager.animateScrollToPage(p) else pager.scrollToPage(p)
                } else if (c.animated) list.animateScrollToItem(p) else list.scrollToItem(p)
            }
            is PdfCommand.Scale -> zoom(c.scale, Offset(vw / 2, vh / 2))
        }
    }
    LaunchedEffect(viewer.target) {
        val t = viewer.target ?: return@LaunchedEffect
        if (paged) {
            pager.animateScrollToPage(t.page.coerceIn(0, count - 1))
        } else {
            val h = sizes[t.page].let { if (o.horizontal) it.width else it.height } * k
            val offset = (t.y * h - (if (o.horizontal) vw else vh) / 3).roundToInt()
            list.animateScrollToItem(t.page, offset.coerceAtLeast(0))
        }
    }
}

/** One page `w`×`h` pixels: a rendering at the fitted size, and a sharp one of the part in view when zoomed. */
@Composable
private fun PageImage(
    viewer: PdfViewer, index: Int, w: Int, h: Int, fit: Float, o: PdfOptions, filter: FilterQuality,
    vw: Float, vh: Float, onDoubleTap: ((Offset) -> Unit)?,
) {
    val doc = viewer.doc ?: return
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()
    val s = viewer.sizes[index]
    val baseW = (s.width * fit).roundToInt().coerceIn(1, 4096)
    val baseH = (s.height * fit).roundToInt().coerceIn(1, 4096)
    val base by produceState<ImageBitmap?>(null, doc, index, baseW, baseH, o.renderAnnotations) {
        value = PdfHub.render(doc, index, baseW, baseH, null, o.renderAnnotations).asImageBitmap()
    }
    // The part in view, in this page's pixels (when zoomed in).
    var visible by remember { mutableStateOf<IntRect?>(null) }
    var topLeft by remember { mutableStateOf(Offset.Zero) }
    val detail by produceState<Pair<IntRect, ImageBitmap>?>(null, visible, w, h, o.renderAnnotations) {
        val v = visible
        if (v == null || w <= baseW * 1.05f) {
            value = null
            return@produceState
        }
        delay(120)
        value = v to PdfHub.render(doc, index, w, h, v, o.renderAnnotations).asImageBitmap()
    }
    val matches = viewer.matches.withIndex().filter { it.value.page == index }
    val current = viewer.current
    Canvas(
        Modifier.size(with(density) { w.toDp() }, with(density) { h.toDp() })
            .onGloballyPositioned { c ->
                val b = c.boundsInWindow()
                val pos = c.localToWindow(Offset.Zero)
                topLeft = pos
                // `boundsInWindow` is already clipped to the scrolling containers.
                visible = if (b.width <= 0f || b.height <= 0f) null else IntRect(
                    (b.left - pos.x).roundToInt().coerceAtLeast(0), (b.top - pos.y).roundToInt().coerceAtLeast(0),
                    (b.right - pos.x).roundToInt().coerceAtMost(w), (b.bottom - pos.y).roundToInt().coerceAtMost(h),
                ).takeIf { it.width > 0 && it.height > 0 }
            }
            .pointerInput(index, w, h, onDoubleTap != null) {
                detectTapGestures(
                    onDoubleTap = onDoubleTap?.let { dt -> { at: Offset -> dt(topLeft + at) } },
                    onTap = { at ->
                        scope.launch {
                            val link = viewer.links(index, w, h).firstOrNull { it.first.contains(at.x.roundToInt(), at.y.roundToInt()) }
                            when {
                                link?.second != null -> PdfHub.ask(viewer.id, PdfCommand.Page(link.second!! + 1, true))
                                link?.third != null -> PdfHub.send(PdfEvent.LinkPressed(viewer.id, link.third!!))
                                else -> {
                                    val pts = w / s.width.coerceAtLeast(1f)
                                    PdfHub.send(PdfEvent.Tapped(viewer.id, (index + 1).toUInt(), (at.x / pts).toDouble(), (at.y / pts).toDouble()))
                                }
                            }
                        }
                    },
                )
            },
    ) {
        drawRect(Color.White)
        base?.let { drawImage(it, dstSize = IntSize(w, h), filterQuality = filter) }
        detail?.let { (r, img) -> drawImage(img, dstOffset = IntOffset(r.left, r.top), dstSize = IntSize(r.width, r.height), filterQuality = filter) }
        for ((i, m) in matches) {
            val color = if (i == current) Color(0x99FF9500) else Color(0x80FFCC00)
            for (r in m.rects) drawRect(color, Offset(r.left * w, r.top * h), Size(r.width * w, r.height * h))
        }
    }
}

/** Scroll indicators: shown while scrolling, then faded out (as on iOS). */
@Composable
private fun Indicators(list: LazyListState, cross: ScrollState, o: PdfOptions, vw: Float, vh: Float) {
    val density = LocalDensity.current
    val moving = list.isScrollInProgress || cross.isScrollInProgress
    val alpha by animateFloatAsState(if (moving) 1f else 0f, tween(if (moving) 150 else 600), label = "pdfIndicators")
    if (alpha == 0f) return
    val thick = with(density) { 3.dp.toPx() }
    val inset = with(density) { 2.dp.toPx() }
    Canvas(Modifier.fillMaxSize()) {
        val color = Color(0x73000000).copy(alpha = 0.45f * alpha)
        // Along the pages: by items (pages of about one size).
        val info = list.layoutInfo
        val first = info.visibleItemsInfo.firstOrNull()
        val n = info.totalItemsCount
        val mainLen = if (o.horizontal) vw else vh
        if (first != null && n > 0) {
            val item = first.size.coerceAtLeast(1).toFloat()
            val total = item * n
            val pos = (first.index * item - first.offset) / (total - mainLen).coerceAtLeast(1f)
            val thumb = (mainLen * mainLen / total).coerceIn(mainLen / 10, mainLen)
            val at = (mainLen - thumb) * pos.coerceIn(0f, 1f)
            val showMain = if (o.horizontal) o.showsHorizontalScrollIndicator else o.showsVerticalScrollIndicator
            if (showMain && total > mainLen) {
                if (o.horizontal) drawLine(color, Offset(at, vh - inset), Offset(at + thumb, vh - inset), thick, StrokeCap.Round)
                else drawLine(color, Offset(vw - inset, at), Offset(vw - inset, at + thumb), thick, StrokeCap.Round)
            }
        }
        // Across the pages (when zoomed in).
        if (cross.maxValue > 0) {
            val len = if (o.horizontal) vh else vw
            val total = len + cross.maxValue
            val thumb = len * len / total
            val at = (len - thumb) * cross.value / cross.maxValue
            val showCross = if (o.horizontal) o.showsVerticalScrollIndicator else o.showsHorizontalScrollIndicator
            if (showCross) {
                if (o.horizontal) drawLine(color, Offset(vw - inset, at), Offset(vw - inset, at + thumb), thick, StrokeCap.Round)
                else drawLine(color, Offset(at, vh - inset), Offset(at + thumb, vh - inset), thick, StrokeCap.Round)
            }
        }
    }
}

/** An indeterminate spinner while the document opens. */
@Composable
private fun Spinner(modifier: Modifier) {
    val t = rememberInfiniteTransition(label = "pdfSpinner")
    val angle by t.animateFloat(0f, 360f, infiniteRepeatable(tween(1000, easing = LinearEasing)), label = "pdfSpinnerAngle")
    val dark = isSystemInDarkTheme()
    Canvas(modifier.size(36.dp)) {
        drawArc(
            if (dark) Color(0xFFAEAEB2) else Color(0xFF8E8E93), angle, 270f, false,
            style = Stroke(width = 3.dp.toPx(), cap = StrokeCap.Round),
        )
    }
}
