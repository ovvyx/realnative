// FlexLayout v0 core: pure algorithm, no UI framework. Mirrored 1:1 by FlexCore.kt (runtime/android).
// Semantics: ADR-0009; shared conformance cases: runtime/conformance/flex-cases.json.
public enum FlexDirection: String, Sendable { case row, column }
public enum FlexJustify: String, Sendable { case start, center, end, spaceBetween = "space-between", spaceAround = "space-around", spaceEvenly = "space-evenly" }
public enum FlexAlign: String, Sendable { case start, center, end, stretch, baseline }

public enum Proposal: Equatable, Sendable {
    case ideal, atMost(Double), exactly(Double)
    var bound: Double? { switch self { case .ideal: nil; case .atMost(let v), .exactly(let v): v } }
}

public struct FlexStyle: Sendable {
    public var direction: FlexDirection
    public var gap: Double
    public var justify: FlexJustify
    public var align: FlexAlign
    public var wrap: Bool
    public init(direction: FlexDirection, gap: Double = 0, justify: FlexJustify = .start, align: FlexAlign = .stretch, wrap: Bool = false) {
        self.direction = direction; self.gap = gap; self.justify = justify; self.align = align; self.wrap = wrap
    }
}

public struct FlexChild {
    public var grow: Double
    /// `flex_shrink(n)`: when the line is longer than the container, this child gives up a share of
    /// the overflow (by `n` × its size, as CSS) and is measured again at the smaller size.
    public var shrink: Double
    /// The child has its own width (`width(..)`), which a stretching column keeps.
    public var fixedWidth: Bool
    /// `align_self(..)`: this child's alignment instead of the container's.
    public var alignSelf: FlexAlign?
    /// (width proposal, height proposal) → (width, height)
    public var measure: (Proposal, Proposal) -> (w: Double, h: Double)
    /// (width, height) → the first text baseline from the top, for `Align::Baseline` in a row. None, or
    /// a view without text: its bottom edge (as CSS).
    public var baseline: ((Double, Double) -> Double)?
    public init(grow: Double = 0, shrink: Double = 0, fixedWidth: Bool = false, alignSelf: FlexAlign? = nil,
                baseline: ((Double, Double) -> Double)? = nil,
                measure: @escaping (Proposal, Proposal) -> (w: Double, h: Double)) {
        self.grow = grow; self.shrink = shrink; self.fixedWidth = fixedWidth; self.alignSelf = alignSelf
        self.baseline = baseline; self.measure = measure
    }
}

public struct FlexFrame: Equatable, Sendable { public var x, y, w, h: Double }
public struct FlexResult: Sendable { public var w, h: Double; public var frames: [FlexFrame] }

public func flexLayout(_ s: FlexStyle, _ children: [FlexChild], width: Proposal, height: Proposal) -> FlexResult {
    let isRow = s.direction == .row
    let mainMax = (isRow ? width : height).bound
    let crossMax = (isRow ? height : width).bound
    // An exact proposal is the container's final size (a fixed size, a stretched or grown child, or the
    // placement pass): children are justified and aligned within it, as in CSS for a definite size.
    func exact(_ p: Proposal) -> Double? { if case .exactly(let v) = p { return v }; return nil }
    let mainExact = exact(isRow ? width : height)
    let crossExact = exact(isRow ? height : width)
    func align(_ i: Int) -> FlexAlign { children[i].alignSelf ?? s.align }
    func crossP(_ i: Int) -> Proposal {
        guard let c = crossMax else { return .ideal }
        // Stretched to a definite width only; under "at most" the column fits its widest child, and
        // the placement pass (exact bounds) stretches the children to that.
        return (!isRow && align(i) == .stretch && crossExact != nil) ? .exactly(c) : .atMost(c)
    }
    // measure in (main, cross) terms
    func m(_ i: Int, _ mainP: Proposal) -> (main: Double, cross: Double) {
        let r = isRow ? children[i].measure(mainP, crossP(i)) : children[i].measure(crossP(i), mainP)
        return isRow ? (r.w, r.h) : (r.h, r.w)
    }
    let atMostMain: Proposal = mainMax.map { .atMost($0) } ?? .ideal

    // 1. lines
    var lines: [[Int]] = []
    if s.wrap, let mm = mainMax {
        var cur: [Int] = []; var used = 0.0
        for i in children.indices {
            let size = m(i, atMostMain).main
            let next = cur.isEmpty ? size : used + s.gap + size
            if !cur.isEmpty && next > mm { lines.append(cur); cur = [i]; used = size } else { cur.append(i); used = next }
        }
        if !cur.isEmpty { lines.append(cur) }
    } else {
        lines = [Array(children.indices)]
    }

    // 2. sizes per line
    var sizes = Array(repeating: (main: 0.0, cross: 0.0), count: children.count)
    var lineMain: [Double] = []; var lineCross: [Double] = []
    let anyGrow = children.contains { $0.grow > 0 }
    for line in lines {
        var used = s.gap * Double(max(0, line.count - 1))
        for i in line where children[i].grow <= 0 { sizes[i] = m(i, atMostMain); used += sizes[i].main }
        // Too long: shrinking children give up the overflow in proportion to shrink × size (CSS).
        if let mm = mainMax, used > mm {
            let shrinking = line.filter { children[$0].grow <= 0 && children[$0].shrink > 0 }
            let weight = shrinking.reduce(0.0) { $0 + children[$1].shrink * sizes[$1].main }
            if weight > 0 {
                let over = used - mm
                for i in shrinking {
                    let target = max(0, sizes[i].main - over * children[i].shrink * sizes[i].main / weight)
                    let r = m(i, .atMost(target))
                    used -= sizes[i].main
                    sizes[i] = (min(r.main, target), r.cross)
                    used += sizes[i].main
                }
            }
        }
        let totalGrow = line.reduce(0.0) { $0 + max(0, children[$1].grow) }
        let free = max(0, (mainMax ?? used) - used)
        for i in line where children[i].grow > 0 {
            // No main size to share (an intrinsic or ideal measurement): the child's own size, as CSS
            // does for an indefinite container. Zero here made a row ask its text at width 0.
            if mainMax == nil { sizes[i] = m(i, .ideal); used += sizes[i].main; continue }
            let main = totalGrow > 0 ? free * children[i].grow / totalGrow : 0
            let r = m(i, .exactly(main)); sizes[i] = (main, r.cross); used += main
        }
        lineMain.append(used)
        lineCross.append(line.map { sizes[$0].cross }.max() ?? 0)
    }

    // Baselines (rows only; a column treats `baseline` as `start`, as CSS): the line is at least as
    // tall as the highest baseline plus the deepest part below one.
    var baselines = Array(repeating: 0.0, count: children.count)
    if isRow {
        for (li, line) in lines.enumerated() {
            var above = 0.0, below = 0.0
            for i in line where align(i) == .baseline {
                baselines[i] = children[i].baseline?(sizes[i].main, sizes[i].cross) ?? sizes[i].cross
                above = max(above, baselines[i]); below = max(below, sizes[i].cross - baselines[i])
            }
            lineCross[li] = max(lineCross[li], above + below)
        }
    }
    func lineBaseline(_ line: [Int]) -> Double {
        line.filter { isRow && align($0) == .baseline }.map { baselines[$0] }.max() ?? 0
    }

    // 3. container size
    let content = lineMain.max() ?? 0
    let containerMain: Double = {
        if let e = mainExact { return e }
        // Only growing children take the free space; `justify` positions children within the content size.
        if let mm = mainMax, anyGrow { return mm }
        return content
    }()
    // A single line takes the whole exact cross size (CSS: single-line container).
    if let e = crossExact, lines.count == 1 { lineCross[0] = e }
    let containerCross = crossExact ?? (lineCross.reduce(0, +) + s.gap * Double(max(0, lines.count - 1)))

    // 4. positions
    var frames = Array(repeating: FlexFrame(x: 0, y: 0, w: 0, h: 0), count: children.count)
    var crossPos = 0.0
    for (li, line) in lines.enumerated() {
        let free = max(0, containerMain - lineMain[li])
        let base = lineBaseline(line)
        let n = Double(line.count)
        var pos: Double; var between = s.gap
        switch s.justify {
        case .start: pos = 0
        case .center: pos = free / 2
        case .end: pos = free
        case .spaceBetween: pos = 0; if n > 1 { between += free / (n - 1) }
        case .spaceAround: pos = free / n / 2; between += free / n
        case .spaceEvenly: pos = free / (n + 1); between += free / (n + 1)
        }
        for i in line {
            let (mainSize, measuredCross) = sizes[i]
            // A column stretches its children to the line (its own width); a child with a fixed width
            // keeps it (as in CSS).
            let crossSize = (!isRow && align(i) == .stretch && !children[i].fixedWidth) ? lineCross[li] : measuredCross
            let off: Double = switch align(i) {
            case .start, .stretch: 0
            case .center: (lineCross[li] - crossSize) / 2
            case .end: lineCross[li] - crossSize
            case .baseline: isRow ? base - baselines[i] : 0
            }
            frames[i] = isRow
                ? FlexFrame(x: pos, y: crossPos + off, w: mainSize, h: crossSize)
                : FlexFrame(x: crossPos + off, y: pos, w: crossSize, h: mainSize)
            pos += mainSize + between
        }
        crossPos += lineCross[li] + s.gap
    }
    return isRow
        ? FlexResult(w: containerMain, h: containerCross, frames: frames)
        : FlexResult(w: containerCross, h: containerMain, frames: frames)
}
