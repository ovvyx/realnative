package dev.realnative.runtime

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.navigation3.rememberViewModelStoreNavEntryDecorator
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.runtime.rememberDecoratedNavEntries
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.ui.NavDisplay
import kotlinx.coroutines.launch

/**
 * Changes whenever app logic handled an event on any screen. A screen that did not send the event
 * pulls its view model again when it is shown (ADR-0013): no FFI for screens nobody sees.
 */
object RNRevision {
    var value by mutableIntStateOf(0)
        private set
    fun bump(): Int { value += 1; return value }
}

/**
 * App logic called `realnative_logic::notify_ui()` (data changed outside an event): bumps
 * [RNRevision], so the shown screens read their view models again and the others when shown.
 */
object RNChanges {
    private var started = false

    /** Started once by the generated `RealNative.install`; `next` waits for the next change. */
    fun listen(next: suspend (ULong) -> ULong) {
        if (started) return
        started = true
        kotlinx.coroutines.MainScope().launch {
            var revision = 0uL
            while (true) {
                revision = next(revision)
                RNRevision.bump()
            }
        }
    }
}

/** One navigation stack (Navigation 3 back stack) and the sheet presented over it. */
class RNNavigator(root: Any, private val close: (() -> Unit)?) {
    val stack = mutableStateListOf(root)
    var sheet by mutableStateOf<Any?>(null)
    fun push(route: Any) { stack.add(route) }
    fun pop() { if (stack.size > 1) stack.removeAt(stack.lastIndex) else close?.invoke() }
    fun popToRoot() { while (stack.size > 1) stack.removeAt(stack.lastIndex) }
    fun present(route: Any) { sheet = route }
    fun dismiss() { close?.invoke() }
}

/**
 * Deep links (`.link(..)` in `#[rn::app]`): the generated root turns a URL into a tab and the screens
 * above its root; the root stack of that tab shows them.
 */
object RNLinks {
    data class Request(val id: Int, val tab: Int, val path: List<Any>)
    var request by mutableStateOf<Request?>(null)
        private set

    fun open(tab: Int, path: List<Any>) {
        request = Request((request?.id ?: 0) + 1, tab, path)
    }

    /** `ui.select_tab(screen)`: [RNTabs] shows the tab whose root route is [root]. */
    data class TabRequest(val id: Int, val root: Any)
    var tabRequest by mutableStateOf<TabRequest?>(null)
        private set

    fun selectTab(root: Any) {
        tabRequest = TabRequest((tabRequest?.id ?: 0) + 1, root)
    }

    /** A link app logic opened (`realnative_logic::open_link`); `resolve` is the generated matcher. */
    fun open(link: String, resolve: (android.net.Uri) -> Pair<Int, List<Any>>?) {
        resolve(android.net.Uri.parse(link))?.let { (tab, path) -> open(tab, path) }
    }

    /** The intent's link once (cold start, then every new intent); `resolve` is the generated matcher. */
    fun handle(intent: android.content.Intent?, resolve: (android.net.Uri) -> Pair<Int, List<Any>>?) {
        val uri = intent?.data ?: return
        intent.data = null // not again after the activity is recreated
        resolve(uri)?.let { (tab, path) -> open(tab, path) }
    }
}

/**
 * The path segments of a deep link: `myapp://projects/7` (custom scheme: host + path) or
 * `https://example.com/projects/7` (a listed host); `null` for other URLs.
 */
fun rnLinkSegments(uri: android.net.Uri, schemes: List<String>, hosts: List<String>): List<String>? {
    val scheme = uri.scheme?.lowercase() ?: ""
    if (scheme in schemes) return listOfNotNull(uri.host) + uri.pathSegments
    if ((scheme == "https" || scheme == "http") && uri.host?.lowercase() in hosts) return uri.pathSegments
    return null
}

/** Applies a deep link request to a root stack of tab `tab`. */
@Composable
private fun RNLinkTarget(nav: RNNavigator, tab: Int, onTab: (() -> Unit)? = null) {
    val r = RNLinks.request
    var handled by rememberSaveable { mutableIntStateOf(0) }
    LaunchedEffect(r?.id) {
        if (r == null || r.tab != tab || r.id == handled) return@LaunchedEffect
        handled = r.id
        onTab?.invoke()
        nav.sheet = null
        nav.popToRoot()
        r.path.forEach { nav.push(it) }
    }
}

val LocalRNNav = staticCompositionLocalOf<RNNavigator?> { null }
private val LocalStackRoot = staticCompositionLocalOf { false }
private val LocalInSheet = staticCompositionLocalOf { false }

/** A navigation stack's back stack and its decorated entries, kept while the stack is not shown (tabs). */
class RNStackState internal constructor(val nav: RNNavigator, val entries: List<NavEntry<Any>>)

@Composable
fun rememberRNStack(root: Any, close: (() -> Unit)? = null, destination: @Composable (Any) -> Unit): RNStackState {
    val nav = remember { RNNavigator(root, close) }
    val entries = rememberDecoratedNavEntries(
        backStack = nav.stack,
        entryDecorators = listOf(
            rememberSaveableStateHolderNavEntryDecorator(),
            // Each screen keeps its model (and the Rust object) while it is on the stack.
            rememberViewModelStoreNavEntryDecorator(),
        ),
        entryProvider = { route ->
            NavEntry(route) {
                CompositionLocalProvider(LocalStackRoot provides (route === nav.stack.first())) {
                    destination(route)
                }
            }
        },
    )
    return remember(nav, entries) { RNStackState(nav, entries) }
}

/** A navigation stack starting at `root`; `destination` shows the screen of a route. */
@Composable
fun RNStack(root: Any, close: (() -> Unit)? = null, linkTab: Int? = null, destination: @Composable (Any) -> Unit) {
    val state = rememberRNStack(root, close, destination)
    if (linkTab != null) RNLinkTarget(state.nav, linkTab)
    RNStackView(state, destination)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RNStackView(state: RNStackState, destination: @Composable (Any) -> Unit) {
    val nav = state.nav
    CompositionLocalProvider(LocalRNNav provides nav) {
        NavDisplay(entries = state.entries, onBack = { nav.pop() })
    }
    val sheet = nav.sheet
    if (sheet != null) {
        val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
        val scope = rememberCoroutineScope()
        val hide: () -> Unit = {
            scope.launch { sheetState.hide() }.invokeOnCompletion { if (!sheetState.isVisible) nav.sheet = null }
        }
        ModalBottomSheet(onDismissRequest = { nav.sheet = null }, sheetState = sheetState) {
            CompositionLocalProvider(LocalInSheet provides true) {
                RNStack(sheet, close = hide, destination = destination)
            }
        }
    }
}

/**
 * System tab bar (Material `NavigationBar`); every tab keeps its own stack, screens and models while
 * another tab is shown (as iOS `TabView`).
 */
@Composable
fun RNTabs(
    titles: List<String>,
    roots: List<Any>,
    icons: List<Int?> = emptyList(),
    showLabels: Boolean = true,
    /** Screens with `ui.hide_tab_bar()`: the bar is hidden while one is on top of the tab's stack. */
    hidesTabBar: (Any) -> Boolean = { false },
    destination: @Composable (Any) -> Unit,
) {
    val stacks = roots.map { rememberRNStack(it, null, destination) }
    var tab by rememberSaveable { mutableIntStateOf(0) }
    stacks.forEachIndexed { i, st -> RNLinkTarget(st.nav, i) { tab = i } }
    val selectRequest = RNLinks.tabRequest
    LaunchedEffect(selectRequest?.id) {
        val i = selectRequest?.let { roots.indexOf(it.root) } ?: -1
        if (i >= 0) tab = i
    }
    val barShown = !hidesTabBar(stacks[tab].nav.stack.last())
    Column(Modifier.fillMaxSize()) {
        Box(Modifier.weight(1f).then(if (barShown) Modifier.consumeWindowInsets(WindowInsets.navigationBars) else Modifier)) {
            RNStackView(stacks[tab], destination)
        }
        if (barShown) NavigationBar {
            titles.forEachIndexed { i, title ->
                NavigationBarItem(
                    selected = tab == i,
                    onClick = { tab = i },
                    icon = {
                        icons.getOrNull(i)?.let {
                            // Without visible labels the title is the icon's accessibility label.
                            val description = if (showLabels) null else title
                            Icon(androidx.compose.ui.res.painterResource(it), contentDescription = description, modifier = Modifier.size(24.dp))
                        }
                    },
                    label = if (showLabels) ({ Text(title) }) else null,
                    alwaysShowLabel = showLabels,
                )
            }
        }
    }
}

/**
 * Screen frame: a Material top app bar with the title and a back button, or no bar on a stack's
 * first screen without a title (as on iOS). The page below does not add the status bar inset again.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RNScreen(title: String?, actions: (@Composable () -> Unit)? = null, content: @Composable () -> Unit) {
    val nav = LocalRNNav.current
    val isRoot = LocalStackRoot.current
    val inSheet = LocalInSheet.current
    val bar = nav != null && (title != null || !isRoot)
    Column(Modifier.fillMaxSize()) {
        if (bar) {
            TopAppBar(
                title = { Text(title ?: "") },
                navigationIcon = {
                    if (!isRoot) {
                        IconButton(onClick = { nav?.pop() }) { Icon(RNIcons.back, contentDescription = "Back") }
                    }
                },
                // `ui.header_right(..)`.
                actions = { actions?.invoke() },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = RNColor.page),
                windowInsets = if (inSheet) WindowInsets(0) else TopAppBarDefaults.windowInsets,
            )
        }
        val consumed = when {
            inSheet -> WindowInsets.safeDrawing.only(WindowInsetsSides.Top)
            bar -> WindowInsets.statusBars
            else -> WindowInsets(0)
        }
        Box(Modifier.weight(1f).consumeWindowInsets(consumed)) { content() }
    }
}

/**
 * The screen pulls its view model again (`refresh`) when it is shown, if app logic handled events
 * elsewhere since; not while a sheet covers it.
 */
@Composable
fun RNRefreshOnShow(refresh: () -> Unit) {
    val nav = LocalRNNav.current
    val revision = RNRevision.value
    val covered = nav?.sheet != null
    androidx.compose.runtime.LaunchedEffect(revision, covered) { if (!covered) refresh() }
}

internal object RNIcons {
    /** Material "arrow back" shape (24dp grid), auto-mirrored for right-to-left layouts. */
    val back: ImageVector by lazy {
        ImageVector.Builder("Back", 24.dp, 24.dp, 24f, 24f, autoMirror = true).apply {
            path(
                stroke = SolidColor(Color.Black), strokeLineWidth = 2f,
                strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round,
            ) {
                moveTo(20f, 12f); lineTo(4f, 12f)
                moveTo(10f, 6f); lineTo(4f, 12f); lineTo(10f, 18f)
            }
        }.build()
    }
}

/**
 * A screen's `ui.on_appear` / `ui.on_disappear`: shown while it is composed (pushes and tabs take it
 * out) and no sheet of its stack covers it. Each change runs its handler once.
 */
@Composable
fun RNScreenVisibility(onAppear: (() -> Unit)?, onDisappear: (() -> Unit)?) {
    val covered = LocalRNNav.current?.sheet != null
    val appear by rememberUpdatedState(onAppear)
    val disappear by rememberUpdatedState(onDisappear)
    val shown = remember { booleanArrayOf(false) }
    LaunchedEffect(covered) {
        if (covered == shown[0]) {
            shown[0] = !covered
            if (covered) disappear?.invoke() else appear?.invoke()
        }
    }
    DisposableEffect(Unit) {
        onDispose {
            if (shown[0]) {
                shown[0] = false
                disappear?.invoke()
            }
        }
    }
}
