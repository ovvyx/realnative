// Text model, colors and box modifiers. Every value is explicit: no platform defaults leak (ADR-0009).
import CoreText
import SwiftUI
import UIKit

public extension Color {
    /// `rgb(0xRRGGBB)` from Rust, or a theme color with a dark variant (`RNTheme.tokenBase + index`).
    init(rgb: UInt32) {
        if rgb >= RNTheme.tokenBase, let pair = RNTheme.color(Int(rgb - RNTheme.tokenBase)) {
            self = RNTheme.dynamic(pair.light, pair.dark)
            return
        }
        self.init(.sRGB, red: Double((rgb >> 16) & 0xFF) / 255, green: Double((rgb >> 8) & 0xFF) / 255,
                  blue: Double(rgb & 0xFF) / 255, opacity: 1)
    }
}

extension UIColor {
    /// `0xRRGGBB`, or a theme value with its alpha in the top byte (`rgba(..)`; 0 there: opaque).
    convenience init(rgb: UInt32) {
        let a = rgb >> 24
        self.init(red: CGFloat((rgb >> 16) & 0xFF) / 255, green: CGFloat((rgb >> 8) & 0xFF) / 255,
                  blue: CGFloat(rgb & 0xFF) / 255, alpha: a == 0 ? 1 : CGFloat(a) / 255)
    }
}

/// The app's theme (ADR-0014): colors with dark variants, the colors of built-in components (roles)
/// and the built-in text styles. Installed once at startup by the generated `RealNative.install`.
public enum RNTheme {
    /// Generated code writes a theme color with a dark variant as `tokenBase + index`.
    public static let tokenBase: UInt32 = 0x0100_0000

    public struct Pair: Sendable {
        public let light: UInt32
        public let dark: UInt32
        public init(light: UInt32, dark: UInt32) { self.light = light; self.dark = dark }
    }

    nonisolated(unsafe) private static var colors: [Pair] = []
    nonisolated(unsafe) static var roles: [String: Pair] = [
        "PAGE": Pair(light: 0xFFFFFF, dark: 0x0B0F19),
        "TEXT": Pair(light: 0x111827, dark: 0xF3F4F6),
        "PRIMARY": Pair(light: 0x2563EB, dark: 0x3B82F6),
        "ON_PRIMARY": Pair(light: 0xFFFFFF, dark: 0xFFFFFF),
        "DISABLED": Pair(light: 0xE5E7EB, dark: 0x374151),
        "ON_DISABLED": Pair(light: 0x4B5563, dark: 0xD1D5DB),
        "INPUT_BACKGROUND": Pair(light: 0xFFFFFF, dark: 0x111827),
        "BORDER": Pair(light: 0x9CA3AF, dark: 0x6B7280),
        "PLACEHOLDER": Pair(light: 0x6B7280, dark: 0x9CA3AF),
    ]
    nonisolated(unsafe) static var textStyles: [RNTextStyle: RNFontSpec] = [:]

    /// `colors`: theme colors with dark variants, by index; `roles`: role name → colors;
    /// `textStyles`: built-in text style overrides.
    public static func install(colors: [Pair], roles: [String: Pair], textStyles: [RNTextStyle: RNFontSpec]) {
        self.colors = colors
        self.roles.merge(roles) { $1 }
        self.textStyles.merge(textStyles) { $1 }
    }

    static func color(_ i: Int) -> Pair? { colors.indices.contains(i) ? colors[i] : nil }

    static func role(_ name: String) -> Color {
        let p = roles[name] ?? Pair(light: 0xFF00FF, dark: 0xFF00FF)
        return dynamic(p.light, p.dark)
    }

    /// One `Color` per light/dark pair: a dynamic color built anew on every access compares unequal to
    /// the previous one, so views (and UIKit views fed from them) would update again and again.
    nonisolated(unsafe) private static var cache: [UInt64: Color] = [:]

    static func dynamic(_ light: UInt32, _ dark: UInt32) -> Color {
        // Theme values may carry an alpha in the top byte: built from UIColor, not `Color(rgb:)`.
        if light == dark { return Color(UIColor(rgb: light)) }
        let key = UInt64(light) << 32 | UInt64(dark)
        if let c = cache[key] { return c }
        let c = Color(UIColor { $0.userInterfaceStyle == .dark ? UIColor(rgb: dark) : UIColor(rgb: light) })
        cache[key] = c
        return c
    }
}

/// Colors of built-in components and chrome: the theme's roles (light and dark).
public enum RNColor {
    public static var page: Color { RNTheme.role("PAGE") }
    public static var text: Color { RNTheme.role("TEXT") }
    public static var primary: Color { RNTheme.role("PRIMARY") }
    public static var onPrimary: Color { RNTheme.role("ON_PRIMARY") }
    /// Disabled controls use their own colors (not opacity): text stays readable (≥ 4.5:1).
    public static var disabled: Color { RNTheme.role("DISABLED") }
    public static var onDisabled: Color { RNTheme.role("ON_DISABLED") }
    /// Text fields: background, border, focused border (= primary), placeholder.
    public static var inputBackground: Color { RNTheme.role("INPUT_BACKGROUND") }
    public static var border: Color { RNTheme.role("BORDER") }
    public static var accent: Color { primary }
    public static var placeholder: Color { RNTheme.role("PLACEHOLDER") }
}

/// A shadow: color, opacity, blur radius and offset in points.
public struct RNShadow: Sendable {
    public let color: UInt32, opacity: Double, radius: CGFloat, x: CGFloat, y: CGFloat
    public init(color: UInt32, opacity: Double, radius: CGFloat, x: CGFloat, y: CGFloat) {
        self.color = color; self.opacity = opacity; self.radius = radius; self.x = x; self.y = y
    }
}

/// Linear gradient background: top → bottom, or leading → trailing.
public struct RNGradient: Sendable {
    public let from: UInt32, to: UInt32, horizontal: Bool
    public init(from: UInt32, to: UInt32, horizontal: Bool) { self.from = from; self.to = to; self.horizontal = horizontal }
    var linear: LinearGradient {
        LinearGradient(colors: [Color(rgb: from), Color(rgb: to)],
                       startPoint: horizontal ? .leading : .top, endPoint: horizontal ? .trailing : .bottom)
    }
}

/// A font: size and line height in points, weight 100–900, family from `assets/fonts` (`nil`: the
/// system font, SF Pro).
public struct RNFontSpec: Sendable, Hashable {
    public let size: CGFloat
    public let lineHeight: CGFloat
    public let weight: Int
    public let family: String?
    public init(size: CGFloat, lineHeight: CGFloat, weight: Int, family: String? = nil) {
        self.size = size
        self.lineHeight = lineHeight
        self.weight = weight
        self.family = family
    }
    /// The app font's face for the weight, `nil` for the system font.
    private var fontName: String? {
        family.flatMap { RNFonts.postScriptName(family: $0, weight: weight) }
    }
    /// The CSS weight as a system font weight.
    private var systemWeight: UIFont.Weight {
        switch weight {
        case ..<150: .ultraLight
        case ..<250: .thin
        case ..<350: .light
        case ..<450: .regular
        case ..<550: .medium
        case ..<650: .semibold
        case ..<750: .bold
        case ..<850: .heavy
        default: .black
        }
    }
    /// At `size` points, not scaled again by Dynamic Type (the shared text scale is applied before).
    func font(size: CGFloat) -> Font {
        if let fontName { return .custom(fontName, fixedSize: size) }
        return Font(uiFont(size: size))
    }
    func uiFont(size: CGFloat) -> UIFont {
        if let fontName, let f = UIFont(name: fontName, size: size) { return f }
        return .systemFont(ofSize: size, weight: systemWeight)
    }
}

/// Text styles: the built-in roles (redefinable by the theme) or a theme font.
public enum RNTextStyle: Sendable, Hashable {
    case title, headline, body, caption, button
    case custom(RNFontSpec)

    var spec: RNFontSpec {
        if let o = RNTheme.textStyles[self] { return o }
        switch self {
        case .title: return RNFontSpec(size: 24, lineHeight: 30, weight: 700)
        case .headline: return RNFontSpec(size: 17, lineHeight: 24, weight: 600)
        case .body: return RNFontSpec(size: 15, lineHeight: 22, weight: 400)
        case .caption: return RNFontSpec(size: 13, lineHeight: 18, weight: 400)
        case .button: return RNFontSpec(size: 15, lineHeight: 20, weight: 600)
        case let .custom(s): return s
        }
    }
    func font(size: CGFloat) -> Font { spec.font(size: size) }
    func uiFont(size: CGFloat) -> UIFont { spec.uiFont(size: size) }
    var size: CGFloat { spec.size }
    var lineHeight: CGFloat { spec.lineHeight }
}

/// One shared text-scale curve (spec §3.4): the platform setting maps to a factor; 1.0 at the default
/// size on both platforms. Android uses `fontScale` directly; iOS maps Dynamic Type sizes to
/// comparable factors.
public enum RNTextScale {
    public static func factor(_ size: DynamicTypeSize) -> CGFloat {
        switch size {
        case .xSmall: 0.82
        case .small: 0.88
        case .medium: 0.94
        case .large: 1.0
        case .xLarge: 1.12
        case .xxLarge: 1.24
        case .xxxLarge: 1.35
        case .accessibility1: 1.6
        case .accessibility2: 1.9
        case .accessibility3: 2.2
        case .accessibility4: 2.5
        case .accessibility5: 2.8
        @unknown default: 1.0
        }
    }
}

/// Snaps a text block to exactly lines × lineHeight (Compose semantics), independent of SwiftUI's
/// pixel rounding (spike 6).
struct LineHeightSnap: Layout {
    let lineHeight: CGFloat
    let extra: CGFloat
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let s = subviews[0].sizeThatFits(proposal)
        let lines = max(1, ((s.height + extra) / lineHeight).rounded())
        return CGSize(width: s.width, height: lines * lineHeight)
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let s = subviews[0].sizeThatFits(ProposedViewSize(width: bounds.width, height: nil))
        subviews[0].place(at: CGPoint(x: bounds.minX, y: bounds.minY + (bounds.height - s.height) / 2),
                          anchor: .topLeading, proposal: ProposedViewSize(width: bounds.width, height: s.height))
    }
    /// The text's baselines where it is drawn (centred in the snapped box): a text shrunk to fit sits
    /// in a box of the full line height, and a row aligned by baseline must find its glyphs.
    func explicitAlignment(of guide: VerticalAlignment, in bounds: CGRect, proposal: ProposedViewSize,
                           subviews: Subviews, cache: inout ()) -> CGFloat? {
        guard guide == .firstTextBaseline || guide == .lastTextBaseline else { return nil }
        let s = subviews[0].sizeThatFits(ProposedViewSize(width: bounds.width, height: nil))
        let d = subviews[0].dimensions(in: ProposedViewSize(width: bounds.width, height: s.height))
        return bounds.minY + (bounds.height - s.height) / 2 + d[guide]
    }
}

public struct RNText: View {
    let text: String
    let style: RNTextStyle
    let color: Color
    let maxLines: Int?
    /// `adjusts_font_size_to_fit`: the smallest fraction of the font size it may shrink to (1: off).
    let minimumScale: CGFloat
    let uppercase: Bool
    let letterSpacing: CGFloat
    let markdown: Bool
    let textAlign: TextAlignment
    let underline: Bool
    let strikethrough: Bool
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.locale) private var locale

    public init(
        _ text: String, style: RNTextStyle = .body, color: Color = RNColor.text, maxLines: Int? = nil,
        minimumScale: CGFloat = 1, uppercase: Bool = false, textAlign: TextAlignment = .leading, letterSpacing: CGFloat = 0,
        markdown: Bool = false, underline: Bool = false, strikethrough: Bool = false
    ) {
        self.textAlign = textAlign
        self.underline = underline
        self.strikethrough = strikethrough
        self.text = text
        self.style = style
        self.color = color
        self.maxLines = maxLines
        self.minimumScale = minimumScale
        self.uppercase = uppercase
        self.letterSpacing = letterSpacing
        self.markdown = markdown
    }

    private static func frameAlignment(_ a: TextAlignment) -> Alignment {
        switch a {
        case .center: .center
        case .trailing: .trailing
        default: .leading
        }
    }

    /// The text to draw: upper-cased, and with `**bold**` / `*italic*` styled for `markdown`.
    private var shown: Text {
        let s = uppercase ? text.uppercased(with: locale) : text
        if markdown, let a = try? AttributedString(
            markdown: s, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace))
        {
            return Text(a)
        }
        return Text(verbatim: s)
    }

    public var body: some View {
        let k = RNTextScale.factor(typeSize)
        let size = style.size * k
        let lineHeight = (style.lineHeight * k).rounded()
        let extra = lineHeight - style.uiFont(size: size).lineHeight
        LineHeightSnap(lineHeight: lineHeight, extra: extra) {
            shown
                .font(style.font(size: size))
                .tracking(letterSpacing)
                .underline(underline)
                .strikethrough(strikethrough)
                .lineSpacing(extra)
                .lineLimit(maxLines)
                .minimumScaleFactor(minimumScale)
                .truncationMode(.tail)
                .foregroundStyle(color)
                .multilineTextAlignment(textAlign)
                .fixedSize(horizontal: false, vertical: true)
                // Centered / trailing lines line up in the whole width the text is given.
                .frame(maxWidth: textAlign == .leading ? nil : .infinity, alignment: Self.frameAlignment(textAlign))
        }
        // One accessibility element with the snapped line box as its frame (same box as Compose).
        .accessibilityElement(children: .combine)
    }
}

public extension View {
    /// Box modifiers in one fixed order, inside out (the Android twin applies the same layers):
    /// padding → size (explicit, min/max, aspect ratio, fill from the parent flex container) →
    /// background (color or gradient) with its shadow → border → clip → opacity → margin → offset.
    /// The background always covers the final box (ADR-0009); margin is outside it.
    ///
    /// A `ViewModifier`, not an inline modifier chain: the chain's type would be nested into the
    /// screen's body type once per box, and the debug runtime demangles that type name when it builds
    /// the view graph (minutes for a large screen).
    func rnBox(paddingH: CGFloat = 0, paddingV: CGFloat = 0, width: CGFloat? = nil, height: CGFloat? = nil,
               fillWidth: Bool = false, fillHeight: Bool = false,
               background: UInt32? = nil, cornerRadius: CGFloat = 0, corners: RNCorners? = nil,
               minWidth: CGFloat? = nil, maxWidth: CGFloat? = nil, minHeight: CGFloat? = nil, maxHeight: CGFloat? = nil,
               aspectRatio: CGFloat? = nil,
               borderWidth: CGFloat = 0, borderColor: UInt32 = 0,
               clip: Bool = false, opacity: Double = 1,
               shadow: RNShadow? = nil,
               gradient: RNGradient? = nil,
               marginH: CGFloat = 0, marginV: CGFloat = 0,
               offsetX: CGFloat = 0, offsetY: CGFloat = 0) -> some View {
        modifier(RNBoxModifier(paddingH: paddingH, paddingV: paddingV, width: width, height: height, fillWidth: fillWidth, fillHeight: fillHeight, background: background, cornerRadius: cornerRadius, corners: corners, minWidth: minWidth, maxWidth: maxWidth, minHeight: minHeight, maxHeight: maxHeight, aspectRatio: aspectRatio, borderWidth: borderWidth, borderColor: borderColor, clip: clip, opacity: opacity, shadow: shadow, gradient: gradient, marginH: marginH, marginV: marginV, offsetX: offsetX, offsetY: offsetY))
    }

    /// Only when a limit is set: a layout with no limits still changes how the view takes the size its
    /// parent offers.
    @ViewBuilder fileprivate func rnLimits(_ minW: CGFloat?, _ maxW: CGFloat?, _ minH: CGFloat?, _ maxH: CGFloat?) -> some View {
        if minW != nil || maxW != nil || minH != nil || maxH != nil {
            RNLimits(minW: minW, maxW: maxW, minH: minH, maxH: maxH) { self.environment(\.rnMaxHeight, maxH) }
        } else {
            self
        }
    }

    @ViewBuilder fileprivate func rnClip(_ shape: UnevenRoundedRectangle?) -> some View {
        if let shape { self.clipShape(shape) } else { self }
    }

    @ViewBuilder fileprivate func rnAspectRatio(_ r: CGFloat?) -> some View {
        if let r { self.aspectRatio(r, contentMode: .fit) } else { self }
    }

    /// `test_id(..)` from Rust: what UI tests find the view by. A container becomes one element that
    /// keeps its children (`.contain`), so the element's frame is the container's.
    func rnTestId(_ id: String) -> some View {
        accessibilityElement(children: .contain).accessibilityIdentifier(id)
    }

    /// `accessibility_label` / `accessibility_hidden` / `heading` from Rust.
    @ViewBuilder
    func rnAccessibility(label: String? = nil, hidden: Bool = false, heading: Bool = false) -> some View {
        if let label {
            self.accessibilityLabel(Text(verbatim: label))
                .accessibilityHidden(hidden)
                .accessibilityAddTraits(heading ? .isHeader : [])
        } else {
            self.accessibilityHidden(hidden)
                .accessibilityAddTraits(heading ? .isHeader : [])
        }
    }
}

/// `corner_radii(..)`: each corner's radius.
public struct RNCorners: Sendable {
    public let topLeft, topRight, bottomRight, bottomLeft: CGFloat
    public init(_ topLeft: CGFloat, _ topRight: CGFloat, _ bottomRight: CGFloat, _ bottomLeft: CGFloat) {
        self.topLeft = topLeft; self.topRight = topRight; self.bottomRight = bottomRight; self.bottomLeft = bottomLeft
    }
}

/// The layers of `rnBox`.
public struct RNBoxModifier: ViewModifier {
    var paddingH: CGFloat
    var paddingV: CGFloat
    var width: CGFloat?
    var height: CGFloat?
    var fillWidth: Bool
    var fillHeight: Bool
    var background: UInt32?
    var cornerRadius: CGFloat
    var corners: RNCorners?
    var minWidth: CGFloat?
    var maxWidth: CGFloat?
    var minHeight: CGFloat?
    var maxHeight: CGFloat?
    var aspectRatio: CGFloat?
    var borderWidth: CGFloat
    var borderColor: UInt32
    var clip: Bool
    var opacity: Double
    var shadow: RNShadow?
    var gradient: RNGradient?
    var marginH: CGFloat
    var marginV: CGFloat
    var offsetX: CGFloat
    var offsetY: CGFloat

    public func body(content: Content) -> some View {
        let c = corners ?? RNCorners(cornerRadius, cornerRadius, cornerRadius, cornerRadius)
        let shape = UnevenRoundedRectangle(
            cornerRadii: .init(topLeading: c.topLeft, bottomLeading: c.bottomLeft, bottomTrailing: c.bottomRight, topTrailing: c.topRight)
        )
        // Only the modifiers this box uses: every SwiftUI modifier is a node in the view graph, built
        // for each list row as it scrolls in, so unused ones (zero padding, no shadow) cost real time.
        let hasBackground = gradient != nil || background != nil || shadow != nil
        return content
            .rnIf(paddingH != 0 || paddingV != 0) { $0.padding(EdgeInsets(top: paddingV, leading: paddingH, bottom: paddingV, trailing: paddingH)) }
            .rnIf(width != nil || height != nil) { $0.frame(width: width, height: height, alignment: .topLeading) }
            .rnLimits(minWidth, maxWidth, minHeight, maxHeight)
            .rnAspectRatio(aspectRatio)
            .rnIf(fillWidth || fillHeight) {
                $0.frame(maxWidth: fillWidth ? .infinity : nil, maxHeight: fillHeight ? .infinity : nil, alignment: .topLeading)
            }
            .rnIf(hasBackground) {
                $0.background {
                    if let gradient {
                        shape.fill(gradient.linear).rnShadow(shadow)
                    } else if let background {
                        shape.fill(Color(rgb: background)).rnShadow(shadow)
                    } else {
                        // A shadow needs a shape to fall from: an invisible fill casts it.
                        shape.fill(Color.white.opacity(0.001)).rnShadow(shadow)
                    }
                }
            }
            .rnIf(borderWidth > 0) { $0.overlay { shape.strokeBorder(Color(rgb: borderColor), lineWidth: borderWidth) } }
            .rnClip(clip ? shape : nil)
            .rnIf(opacity != 1) { $0.opacity(opacity) }
            .rnIf(marginH != 0 || marginV != 0) { $0.padding(EdgeInsets(top: marginV, leading: marginH, bottom: marginV, trailing: marginH)) }
            .rnIf(offsetX != 0 || offsetY != 0) { $0.offset(x: offsetX, y: offsetY) }
    }
}

extension View {
    /// `transform` applied when `condition` holds. The condition is fixed for a given call site (a
    /// box's settings), so the view's identity does not change between updates.
    @ViewBuilder func rnIf<V: View>(_ condition: Bool, _ transform: (Self) -> V) -> some View {
        if condition { transform(self) } else { self }
    }

    /// A shadow only when there is one (a clear, zero-radius shadow still adds a render pass).
    @ViewBuilder func rnShadow(_ shadow: RNShadow?) -> some View {
        if let shadow {
            self.shadow(color: Color(rgb: shadow.color).opacity(shadow.opacity), radius: shadow.radius, x: shadow.x, y: shadow.y)
        } else {
            self
        }
    }
}

public enum RNFonts {
    /// The app's families (`assets/fonts`): family → weight → PostScript name.
    nonisolated(unsafe) private static var families: [String: [Int: String]] = [:]

    /// Registers the app's font files from its bundle (generated code, at start).
    public static func register(app bundle: Bundle, fonts: [(family: String, weight: Int, file: String)]) {
        for f in fonts {
            let parts = f.file.split(separator: ".", maxSplits: 1).map(String.init)
            guard parts.count == 2,
                  let url = bundle.url(forResource: parts[0], withExtension: parts[1])
                      ?? bundle.url(forResource: parts[0], withExtension: parts[1], subdirectory: "fonts")
            else { continue }
            CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
            let descriptors = CTFontManagerCreateFontDescriptorsFromURL(url as CFURL) as? [CTFontDescriptor] ?? []
            if let name = descriptors.first.flatMap({ CTFontDescriptorCopyAttribute($0, kCTFontNameAttribute) as? String }) {
                families[f.family, default: [:]][f.weight] = name
            }
        }
    }

    /// The face of `family` closest to `weight` (CSS matching: the exact weight, else the nearest).
    static func postScriptName(family: String, weight: Int) -> String? {
        guard let faces = families[family] else { return nil }
        return faces.min { abs($0.key - weight) < abs($1.key - weight) || (abs($0.key - weight) == abs($1.key - weight) && $0.key > $1.key) }?.value
    }
}

/// `min_width` / `max_width` / `min_height` / `max_height`: the view keeps its own size, clamped to the
/// limits (Compose `widthIn` / `heightIn`, CSS min/max). A SwiftUI flexible frame would instead take
/// whatever its parent offers up to the maximum: a multiline field with `max_height` grew to it when
/// a column placed it, though it was measured at its content height.
struct RNLimits: Layout {
    let minW, maxW, minH, maxH: CGFloat?

    private func clamp(_ v: CGFloat, _ lo: CGFloat?, _ hi: CGFloat?) -> CGFloat {
        var x = v
        if let hi { x = min(x, hi) }
        if let lo { x = max(x, lo) }
        return x
    }

    /// The offer passed on: within the limits (an unlimited offer stays the child's to answer).
    private func offer(_ v: CGFloat?, _ lo: CGFloat?, _ hi: CGFloat?) -> CGFloat? {
        guard let v else { return nil }
        return v.isFinite ? clamp(v, lo, hi) : (hi ?? v)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let child = subviews.first else { return .zero }
        let s = child.sizeThatFits(ProposedViewSize(width: offer(proposal.width, minW, maxW),
                                                    height: offer(proposal.height, minH, maxH)))
        return CGSize(width: clamp(s.width, minW, maxW), height: clamp(s.height, minH, maxH))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(bounds.size))
    }
}

extension EnvironmentValues {
    /// `max_height` of the box around a view: a multiline input scrolls its text beyond it.
    @Entry var rnMaxHeight: CGFloat? = nil
}
