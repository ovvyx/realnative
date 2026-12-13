// SwiftUI wrapper: runs FlexCore inside SwiftUI's own layout pass. No Rust, no FFI.
import SwiftUI

struct FlexGrowKey: LayoutValueKey { static let defaultValue: Double = 0 }
struct FlexShrinkKey: LayoutValueKey { static let defaultValue: Double = 0 }
struct FlexFixedWidthKey: LayoutValueKey { static let defaultValue = false }
struct FlexAlignSelfKey: LayoutValueKey { static let defaultValue: FlexAlign? = nil }

public struct FlexLayout: Layout {
    public var style: FlexStyle
    /// The size along that axis is fixed or filled (generated from `width(..)` / stretch / `flex`): the
    /// offered size is taken exactly, as Compose's fixed constraints, so children are justified and
    /// aligned within it rather than within their own extent.
    public var definiteWidth: Bool
    public var definiteHeight: Bool
    /// `min_width` / `min_height` of the box, less its padding: the container is at least this big, so
    /// its children are justified and aligned within it (Compose: `widthIn` / `heightIn` constraints).
    public var minWidth: CGFloat?
    public var minHeight: CGFloat?
    public init(_ style: FlexStyle, definiteWidth: Bool = false, definiteHeight: Bool = false,
                minWidth: CGFloat? = nil, minHeight: CGFloat? = nil) {
        self.style = style; self.definiteWidth = definiteWidth; self.definiteHeight = definiteHeight
        self.minWidth = minWidth; self.minHeight = minHeight
    }

    private func proposal(_ v: CGFloat?, definite: Bool = false) -> Proposal {
        guard let v, v.isFinite else { return .ideal }
        return definite ? .exactly(Double(v)) : .atMost(Double(v))
    }

    private func run(_ p: ProposedViewSize, _ subviews: Subviews) -> FlexResult {
        run(proposal(p.width, definite: definiteWidth), proposal(p.height, definite: definiteHeight), subviews)
    }

    private func run(_ w: Proposal, _ h: Proposal, _ subviews: Subviews) -> FlexResult {
        let column = style.direction == .column
        let children = subviews.map { sv in
            FlexChild(grow: sv[FlexGrowKey.self], shrink: sv[FlexShrinkKey.self], fixedWidth: sv[FlexFixedWidthKey.self], alignSelf: sv[FlexAlignSelfKey.self],
                      baseline: { w, h in Double(sv.dimensions(in: ProposedViewSize(width: w, height: h))[.firstTextBaseline]) }) { w, h in
                func c(_ p: Proposal) -> CGFloat? { p.bound.map { CGFloat($0) } }
                // A column measures its children at their own width when its width is not fixed
                // ("at most"): children that fill their width (stretch) would otherwise report the
                // whole bound. The placement pass then stretches them to the column (exact bounds).
                // One measurement when the ideal width fits: every extra one multiplies down the tree.
                if column, case .atMost(let bound) = w {
                    let ideal = sv.sizeThatFits(ProposedViewSize(width: nil, height: c(h)))
                    if ideal.width <= CGFloat(bound) { return (Double(ideal.width), Double(ideal.height)) }
                    let s = sv.sizeThatFits(ProposedViewSize(width: CGFloat(bound), height: c(h)))
                    return (Double(min(s.width, CGFloat(bound))), Double(s.height))
                }
                let s = sv.sizeThatFits(ProposedViewSize(width: c(w), height: c(h)))
                return (Double(s.width), Double(s.height))
            }
        }
        return flexLayout(style, children, width: w, height: h)
    }

    public func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let r = run(proposal, subviews)
        return CGSize(width: max(CGFloat(r.w), minWidth ?? 0), height: max(CGFloat(r.h), minHeight ?? 0))
    }

    /// The box's text baseline, for a row around it aligned by baseline: its first child's (as CSS).
    public func explicitAlignment(of guide: VerticalAlignment, in bounds: CGRect, proposal: ProposedViewSize,
                                  subviews: Subviews, cache: inout ()) -> CGFloat? {
        guard guide == .firstTextBaseline, let first = subviews.first else { return nil }
        let f = run(.exactly(Double(bounds.width)), .exactly(Double(bounds.height)), subviews).frames[0]
        return bounds.minY + CGFloat(f.y) + first.dimensions(in: ProposedViewSize(width: f.w, height: f.h))[guide]
    }

    public func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        // The bounds are the final size: lay out within them exactly (Compose: fixed constraints).
        let r = run(.exactly(Double(bounds.width)), .exactly(Double(bounds.height)), subviews)
        for (sv, f) in zip(subviews, r.frames) {
            sv.place(at: CGPoint(x: bounds.minX + f.x, y: bounds.minY + f.y), anchor: .topLeading,
                     proposal: ProposedViewSize(width: f.w, height: f.h))
        }
    }
}

public extension View {
    /// `flex(n)` from Rust: grow factor read by the parent `FlexLayout`. Must be the outermost modifier.
    func rnGrow(_ grow: Double) -> some View { layoutValue(key: FlexGrowKey.self, value: grow) }
    /// `flex_shrink(n)` from Rust: this view's share of an overflowing line, read by the parent
    /// `FlexLayout`. Must be the outermost modifier.
    func rnShrink(_ shrink: Double) -> some View { layoutValue(key: FlexShrinkKey.self, value: shrink) }
    /// The view has its own width (`width(..)`): a stretching column keeps it.
    func rnFixedWidth() -> some View { layoutValue(key: FlexFixedWidthKey.self, value: true) }
    /// `align_self(..)`: this view's alignment in its flex container.
    func rnAlignSelf(_ align: FlexAlign) -> some View { layoutValue(key: FlexAlignSelfKey.self, value: align) }
}
