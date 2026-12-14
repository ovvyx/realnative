import SwiftUI

/// Changes whenever app logic handled an event on any screen. A screen that did not send the event
/// pulls its view model again when it becomes visible (ADR-0013): no FFI for screens nobody sees.
@MainActor @Observable
public final class RNRevision {
    public static let shared = RNRevision()
    public private(set) var value = 0
    public func bump() -> Int {
        value += 1
        return value
    }
}

/// Changes when app logic called `realnative_logic::notify_ui()` (data changed outside an event):
/// the shown screens read their view models again, the others when they are shown.
@MainActor @Observable
public final class RNChanges {
    public static let shared = RNChanges()
    public private(set) var value = 0
    public func bump() {
        value += 1
        _ = RNRevision.shared.bump()
    }
}

/// One navigation stack (`NavigationStack(path:)`) and the sheet presented over it.
@MainActor @Observable
public final class RNNavigator<Route: Hashable> {
    public var path: [Route] = []
    public var sheet: RNSheetItem<Route>?
    /// Closes the sheet that holds this stack; `nil` for a root stack.
    @ObservationIgnored let close: (() -> Void)?
    /// Bumped when the sheet over this stack was dismissed: the screen below re-checks its data.
    public private(set) var sheetDismissals = 0

    public init(close: (() -> Void)? = nil) { self.close = close }

    public func push(_ route: Route) { path.append(route) }
    public func pop() {
        if !path.isEmpty { path.removeLast() } else { close?() }
    }
    public func popToRoot() { path.removeAll() }
    public func present(_ route: Route) { sheet = RNSheetItem(route: route) }
    public func dismiss() { close?() }
    func sheetDismissed() { sheetDismissals += 1 }
}

/// Deep links (`.link(..)` in `#[rn::app]`): the generated root turns a URL into a tab and the
/// screens above its root; the root stack of that tab shows them.
@MainActor @Observable
public final class RNLinks {
    public static let shared = RNLinks()
    public struct Request: Equatable {
        public let id: Int
        public let tab: Int
        public let path: [AnyHashable]
    }
    public private(set) var request: Request?

    public func open(tab: Int, path: [AnyHashable]) {
        request = Request(id: (request?.id ?? 0) + 1, tab: tab, path: path)
    }

    /// `ui.select_tab(screen)`: the generated tab root shows the tab whose root route is `root`.
    public struct TabRequest: Equatable {
        public let id: Int
        public let root: AnyHashable
    }
    public private(set) var tabRequest: TabRequest?

    public func selectTab(_ root: AnyHashable) {
        tabRequest = TabRequest(id: (tabRequest?.id ?? 0) + 1, root: root)
    }
}

/// The path segments of a deep link: `myapp://projects/7` (custom scheme: host + path) or
/// `https://example.com/projects/7` (a listed host); `nil` for other URLs.
public func rnLinkSegments(_ url: URL, schemes: [String], hosts: [String]) -> [String]? {
    let scheme = url.scheme?.lowercased() ?? ""
    let path = url.pathComponents.filter { $0 != "/" }
    if schemes.contains(scheme) {
        return (url.host(percentEncoded: false).map { [$0] } ?? []) + path
    }
    if (scheme == "https" || scheme == "http"), let host = url.host(percentEncoded: false)?.lowercased(), hosts.contains(host) {
        return path
    }
    return nil
}

public struct RNSheetItem<Route: Hashable>: Identifiable {
    public let id = UUID()
    public let route: Route
}

/// A navigation stack starting at `root`; `destination` builds the screen of a route.
public struct RNStack<Route: Hashable, Screen: View>: View {
    let root: Route
    let destination: @MainActor (Route) -> Screen
    /// The tab this root stack belongs to (deep links); `nil` for sheets.
    let linkTab: Int?
    @State private var nav: RNNavigator<Route>
    @State private var handledLink = 0

    public init(root: Route, close: (() -> Void)? = nil, linkTab: Int? = nil, @ViewBuilder destination: @escaping @MainActor (Route) -> Screen) {
        self.root = root
        self.destination = destination
        self.linkTab = linkTab
        _nav = State(initialValue: RNNavigator(close: close))
    }

    public var body: some View {
        @Bindable var nav = nav
        NavigationStack(path: $nav.path) {
            destination(root)
                .environment(\.rnStackRoot, true)
                .navigationDestination(for: Route.self) { destination($0) }
        }
        .environment(nav)
        .sheet(item: $nav.sheet, onDismiss: { nav.sheetDismissed() }) { item in
            RNStack(root: item.route, close: { nav.sheet = nil }, destination: destination)
        }
        // On appear too: a link that arrived before this tab was first shown (cold start).
        .task(id: RNLinks.shared.request?.id) {
            guard let tab = linkTab, let r = RNLinks.shared.request, r.tab == tab, r.id != handledLink else { return }
            handledLink = r.id
            nav.sheet = nil
            nav.path = r.path.compactMap { $0 as? Route }
        }
    }
}

extension EnvironmentValues {
    /// `true` for the first screen of a stack (it has no back button).
    @Entry public var rnStackRoot = false
    /// `true` while another tab is selected: the screens of this tab are not seen. (A tab view
    /// on iOS 18 does not run `onAppear` / `onDisappear` again on later tab switches.)
    @Entry public var rnTabHidden = false
}

/// Navigation bar of a screen: the title (inline), or no bar on a stack's first
/// screen without a title.
struct RNScreenChrome: ViewModifier {
    let title: String?
    /// `ui.hide_tab_bar()`: the screen covers the tab bar.
    let hidesTabBar: Bool
    /// `ui.disable_back_swipe()`: false.
    let backSwipe: Bool
    @Environment(\.rnStackRoot) private var isRoot

    func body(content: Content) -> some View {
        content
            .navigationTitle(title ?? "")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar(title == nil && isRoot ? .hidden : .automatic, for: .navigationBar)
            .toolbar(hidesTabBar ? .hidden : .automatic, for: .tabBar)
            .background { if !backSwipe { RNBackSwipeOff().frame(width: 0, height: 0) } }
    }
}

/// Turns the navigation controller's swipe-back gestures off while the screen is shown (the edge
/// swipe, and the swipe from anywhere in the content on iOS 26), and back on when it goes.
struct RNBackSwipeOff: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> Controller { Controller() }
    func updateUIViewController(_ controller: Controller, context: Context) {}

    final class Controller: UIViewController {
        private weak var navigation: UINavigationController?

        private func set(_ on: Bool) {
            navigation?.interactivePopGestureRecognizer?.isEnabled = on
            if #available(iOS 26.0, *) {
                navigation?.interactiveContentPopGestureRecognizer?.isEnabled = on
            }
        }

        override func viewDidAppear(_ animated: Bool) {
            super.viewDidAppear(animated)
            navigation = navigationController
            set(false)
        }

        override func viewWillDisappear(_ animated: Bool) {
            super.viewWillDisappear(animated)
            set(true)
        }
    }
}

extension View {
    public func rnScreen(title: String?, hidesTabBar: Bool = false, backSwipe: Bool = true) -> some View {
        modifier(RNScreenChrome(title: title, hidesTabBar: hidesTabBar, backSwipe: backSwipe))
    }

    /// Pulls the view model again when the screen appears or a sheet over it closes, if app logic
    /// handled events elsewhere since (`refresh` is called only then).
    public func rnRefresh<Route: Hashable>(_ nav: RNNavigator<Route>?, refresh: @escaping () -> Void) -> some View {
        self
            .onAppear(perform: refresh)
            .onChange(of: nav?.sheetDismissals ?? 0) { refresh() }
            .onChange(of: RNChanges.shared.value) { refresh() }
    }
}

/// Opens a link with the system; a malformed URL is ignored.
@MainActor public func rnOpen(_ openURL: OpenURLAction, _ url: String) {
    if let u = URL(string: url) { openURL(u) }
}

/// A screen's `ui.on_appear` / `ui.on_disappear`: shown while it is in the hierarchy (pushes take it
/// out), its tab is selected and no sheet of its stack covers it. Each change runs its handler once.
struct RNScreenVisibility: ViewModifier {
    let covered: Bool
    let appear: (() -> Void)?
    let disappear: (() -> Void)?
    @Environment(\.rnTabHidden) private var tabHidden
    @State private var onScreen = false
    @State private var shown = false

    func body(content: Content) -> some View {
        content
            .onAppear {
                onScreen = true
                update(covered: covered)
            }
            .onDisappear {
                // A tab switch is followed by `tabHidden` (the tab view does not run `onAppear`
                // again when the tab comes back): only a push or a close takes the screen out.
                if !tabHidden { onScreen = false }
                update(covered: covered)
            }
            .onChange(of: covered) { _, now in update(covered: now) }
            .onChange(of: tabHidden) { _, now in update(covered: covered, tabHidden: now) }
    }

    private func update(covered: Bool, tabHidden: Bool? = nil) {
        let now = onScreen && !covered && !(tabHidden ?? self.tabHidden)
        guard now != shown else { return }
        shown = now
        if now { appear?() } else { disappear?() }
    }
}

extension View {
    /// Generated for a screen with `ui.on_appear` or `ui.on_disappear`.
    public func rnScreenVisibility(covered: Bool, appear: (() -> Void)?, disappear: (() -> Void)?) -> some View {
        modifier(RNScreenVisibility(covered: covered, appear: appear, disappear: disappear))
    }
}
