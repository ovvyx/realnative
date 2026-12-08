// Built-in controls. Drawn by RealNative (identical on both platforms) but built on SwiftUI
// `Button`, so VoiceOver gets the button trait, the label and the disabled state for free (spec §3.4).
import SwiftUI

/// `button(label)`: primary button, min height 48 (touch target), label centered.
public struct RNButton: View {
    let title: String
    let enabled: Bool
    let fill: Bool
    let hitSlop: CGFloat
    let hitShape: RNHitShape
    let pressedOpacity: Double
    let longPress: (@MainActor () -> Void)?
    let action: @MainActor () -> Void

    public init(_ title: String, enabled: Bool = true, fill: Bool = false, hitSlop: CGFloat = 0,
                hitShape: RNHitShape = .rect, pressedOpacity: Double = 0.7,
                longPress: (@MainActor () -> Void)? = nil, action: @escaping @MainActor () -> Void) {
        self.title = title
        self.enabled = enabled
        self.fill = fill
        self.hitSlop = hitSlop
        self.hitShape = hitShape
        self.pressedOpacity = pressedOpacity
        self.longPress = longPress
        self.action = action
    }

    public var body: some View {
        RNTouchArea(slop: hitSlop, shape: hitShape, pressedOpacity: pressedOpacity, longPress: longPress, action: action,
                    label: RNText(title, style: .button, color: enabled ? RNColor.onPrimary : RNColor.onDisabled)
                        .padding(.horizontal, 16)
                        .frame(maxWidth: fill ? .infinity : nil, minHeight: 48)
                        .background(RoundedRectangle(cornerRadius: 10).fill(enabled ? RNColor.primary : RNColor.disabled)))
            .disabled(!enabled)
    }
}

/// `pressable(content)`: any content as one accessible button, with an optional touch area larger
/// than the content (`hit_slop`) and a touch shape (`hit_shape`).
public struct RNPressable<Content: View>: View {
    let enabled: Bool
    let hitSlop: CGFloat
    let hitShape: RNHitShape
    let pressedOpacity: Double
    let longPress: (@MainActor () -> Void)?
    /// The content has its own controls (generated): see `body`.
    let container: Bool
    let action: @MainActor () -> Void
    let content: Content

    public init(enabled: Bool = true, hitSlop: CGFloat = 0, hitShape: RNHitShape = .rect, pressedOpacity: Double = 0.4,
                longPress: (@MainActor () -> Void)? = nil, container: Bool = false,
                action: @escaping @MainActor () -> Void, @ViewBuilder content: () -> Content) {
        self.enabled = enabled
        self.hitSlop = hitSlop
        self.hitShape = hitShape
        self.pressedOpacity = pressedOpacity
        self.longPress = longPress
        self.container = container
        self.action = action
        self.content = content()
    }

    @Environment(\.rnInheritedActions) private var inherited

    public var body: some View {
        pressable
            .modifier(RNInheritedActionsModifier(actions: inherited))
            // Buttons inside this one do not take the actions again.
            .environment(\.rnInheritedActions, [])
    }

    @ViewBuilder private var pressable: some View {
        if container {
            // A touch area over the content would take the taps of the controls inside it. A tap
            // gesture on the content instead loses to them (the innermost control wins, as in UIKit
            // and Compose), and the controls stay separate accessibility elements.
            RNTapFlash(opacity: pressedOpacity, enabled: enabled, action: action) { content }
                .modifier(RNContainerLongPress(enabled: enabled, longPress: longPress))
                .accessibilityElement(children: .contain)
                .accessibilityAction { if enabled { action() } }
                .opacity(enabled ? 1 : 0.4)
        } else {
            RNTouchArea(slop: hitSlop, shape: hitShape, pressedOpacity: pressedOpacity, longPress: longPress, action: action, label: content)
                .disabled(!enabled)
                .compositingGroup()
                .opacity(enabled ? 1 : 0.4)
        }
    }
}

/// A `pressable` with controls inside: a tap gesture on the content (see `RNPressable.body`) that
/// shows the tap as the touch area does (dims, then fades back).
private struct RNTapFlash<Content: View>: View {
    let opacity: Double
    let enabled: Bool
    let action: @MainActor () -> Void
    @ViewBuilder let content: Content
    @State private var dimmed = false
    @State private var fade = 0

    var body: some View {
        content
            .compositingGroup()
            .opacity(dimmed ? opacity : 1)
            .contentShape(Rectangle())
            .onTapGesture {
                guard enabled else { return }
                fade += 1
                let mine = fade
                var t = Transaction()
                t.disablesAnimations = true
                withTransaction(t) { dimmed = true }
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.06) {
                    guard fade == mine else { return }
                    withAnimation(.easeOut(duration: 0.25)) { dimmed = false }
                }
                action()
            }
    }
}

private struct RNContainerLongPress: ViewModifier {
    let enabled: Bool
    let longPress: (@MainActor () -> Void)?
    func body(content: Content) -> some View {
        if let longPress {
            content
                .onLongPressGesture(minimumDuration: 0.5) { if enabled { longPress() } }
                .accessibilityAction(named: Text("Long press")) { if enabled { longPress() } }
        } else {
            content
        }
    }
}

/// Root container of every generated screen: page background, safe areas respected, content at the
/// top leading corner and filling the width.
public struct RNRoot<Content: View>: View {
    let content: Content
    /// `ui.background_image(..)`: under the whole screen, filling it.
    let backgroundImage: Image?
    /// `ui.background_color(..)`: instead of the page color.
    let backgroundColor: Color?
    public init(backgroundImage: Image? = nil, backgroundColor: Color? = nil, @ViewBuilder content: () -> Content) {
        self.backgroundImage = backgroundImage
        self.backgroundColor = backgroundColor
        self.content = content()
    }

    public var body: some View {
        content
            .frame(width: RNDebug.width, alignment: .topLeading)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .background {
                ZStack {
                    backgroundColor ?? RNColor.page
                    if let backgroundImage {
                        // Sized by the screen, not by the picture: `scaledToFill` would widen the layout.
                        Color.clear.overlay { backgroundImage.resizable().scaledToFill() }.clipped()
                    }
                }
                .ignoresSafeArea()
            }
    }
}

public enum RNDebug {
    /// Debug builds: launch argument `-rn-width <points>` fixes the content width, so screens can be
    /// compared with Android pixel by pixel on devices of different widths.
    public static let width: CGFloat? = {
        #if DEBUG
        let args = ProcessInfo.processInfo.arguments
        if let i = args.firstIndex(of: "-rn-width"), i + 1 < args.count, let w = Double(args[i + 1]) { return w }
        #endif
        return nil
    }()
}

/// Content built in its own `body`, not by the view that holds it. Generated screens put large parts
/// (a pressable's content, a native view's slots, a modal) in one: built where they are written,
/// the whole screen would be made in one chain of nested closures, and in debug builds (big,
/// unoptimized frames) that overflowed the main thread's stack on a device.
public struct RNDeferred<Content: View>: View {
    let make: () -> Content
    public init(@ViewBuilder _ make: @escaping () -> Content) { self.make = make }
    public var body: some View { make() }
}

/// A screen reader action an enclosing native view offers (a swipe card's answers).
public struct RNInheritedAction: Sendable {
    public let name: String
    public let action: @MainActor @Sendable () -> Void
    public init(name: String, action: @escaping @MainActor @Sendable () -> Void) {
        self.name = name
        self.action = action
    }
}

private struct RNInheritedActionsKey: EnvironmentKey {
    static let defaultValue: [RNInheritedAction] = []
}

public extension EnvironmentValues {
    /// Actions of an enclosing native view: the first `RNPressable` inside takes them as its own, as
    /// VoiceOver focuses that button and not the view.
    var rnInheritedActions: [RNInheritedAction] {
        get { self[RNInheritedActionsKey.self] }
        set { self[RNInheritedActionsKey.self] = newValue }
    }
}

private struct RNInheritedActionsModifier: ViewModifier {
    let actions: [RNInheritedAction]
    func body(content: Content) -> some View {
        if actions.isEmpty {
            content
        } else {
            content.accessibilityActions {
                ForEach(actions.indices, id: \.self) { i in
                    // Verbatim: a literal key would be extracted into the app's String Catalog.
                    Button { actions[i].action() } label: { Text(verbatim: actions[i].name) }
                }
            }
        }
    }
}
