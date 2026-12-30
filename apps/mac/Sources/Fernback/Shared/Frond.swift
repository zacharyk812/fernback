import SwiftUI

/// Fernback's emblem: a young fern leaf that uncurls as it grows. The app icon has the same outline.
struct Frond: View {
    var growth: Double = 1

    var body: some View {
        ZStack {
            FrondShape(growth: growth, part: .leaves).opacity(0.5)
            FrondShape(growth: growth, part: .stem)
        }
        .aspectRatio(0.84, contentMode: .fit)
        .accessibilityHidden(true)
    }
}

/// A frond that keeps growing while the agent works.
struct GrowingFrond: View {
    var isGrowing: Bool
    var growth: Double = 1
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        if isGrowing, !reduceMotion {
            PhaseAnimator([0.3, 1]) { Frond(growth: $0) } animation: { phase in
                phase == 1 ? .easeInOut(duration: 2.6) : .easeIn(duration: 0.9)
            }
        } else {
            Frond(growth: growth).animation(reduceMotion ? nil : .smooth(duration: 0.8), value: growth)
        }
    }
}

/// `t` runs along the stem: 0 is the heart of the curl, 1 where the curl begins, 2 the foot.
private nonisolated struct FrondShape: Shape {
    enum Part { case stem, leaves }

    var growth: Double
    var part: Part

    var animatableData: Double {
        get { growth }
        set { growth = newValue }
    }

    private static let center = CGPoint(x: 566, y: 406)
    private static let radius = 206.0
    private static let bounds = CGRect(x: 205, y: 82, width: 620, height: 830)
    private static let leaves: [(t: Double, length: Double, side: Double)] = [
        (0.60, 100, 1), (0.69, 114, 1), (0.78, 126, 1), (0.87, 134, 1), (0.96, 138, 1), (1.2, 140, 1),
        (1.43, 118, -1), (1.44, 136, 1), (1.64, 120, -1), (1.69, 118, 1),
    ]

    func path(in rect: CGRect) -> Path {
        let tip = 2 - 2 * min(max(growth, 0.02), 1)
        let path = part == .stem ? stem(from: tip) : leaves(from: tip)
        let scale = min(rect.width / Self.bounds.width, rect.height / Self.bounds.height)
        return path.applying(
            CGAffineTransform(translationX: rect.midX, y: rect.midY)
                .scaledBy(x: scale, y: scale)
                .translatedBy(x: -Self.bounds.midX, y: -Self.bounds.midY)
        )
    }

    private func stem(from tip: Double) -> Path {
        let steps = 160
        var left: [CGPoint] = [], right: [CGPoint] = []
        for step in 0...steps {
            let t = tip + (2 - tip) * Double(step) / Double(steps)
            let point = point(t), normal = normal(t), half = halfWidth(t)
            left.append(CGPoint(x: point.x + normal.x * half, y: point.y + normal.y * half))
            right.append(CGPoint(x: point.x - normal.x * half, y: point.y - normal.y * half))
        }
        var path = Path()
        path.addLines(left + right.reversed())
        path.closeSubpath()
        for t in [tip, 2] {
            let point = point(t), half = halfWidth(t)
            let cap = Path(ellipseIn: CGRect(x: point.x - half, y: point.y - half, width: half * 2, height: half * 2))
            path = path.union(cap)
        }
        return path
    }

    private func leaves(from tip: Double) -> Path {
        var path = Path()
        for leaf in Self.leaves {
            // Each leaf opens once the stem has grown past it.
            let size = min(max((leaf.t - tip) / 0.35, 0), 1) * leaf.length
            guard size > 1 else { continue }
            let point = point(leaf.t), normal = normal(leaf.t), half = halfWidth(leaf.t)
            let out = CGPoint(x: normal.x * leaf.side, y: normal.y * leaf.side)
            let forward = CGPoint(x: normal.y, y: -normal.x)
            var along = CGPoint(x: out.x - forward.x * 0.55, y: out.y - forward.y * 0.55)
            let length = hypot(along.x, along.y)
            along = CGPoint(x: along.x / length, y: along.y / length)
            // Start at the stem's edge, so the translucent leaf never shows through it.
            let base = CGPoint(x: point.x + out.x * half * 0.96, y: point.y + out.y * half * 0.96)
            func place(_ distance: Double, _ width: Double) -> CGPoint {
                CGPoint(
                    x: base.x + along.x * size * distance - along.y * size * 0.33 * width,
                    y: base.y + along.y * size * distance + along.x * size * 0.33 * width
                )
            }
            path.move(to: base)
            path.addCurve(to: place(1, 0), control1: place(0.15, 1.1), control2: place(0.7, 1.05))
            path.addCurve(to: base, control1: place(0.7, -1.05), control2: place(0.15, -1.1))
        }
        return path
    }

    private func halfWidth(_ t: Double) -> Double { 17 + 25 * min(t, 1) + 8 * max(t - 1, 0) }

    private func point(_ t: Double) -> CGPoint {
        let center = Self.center, radius = Self.radius
        if t <= 1 {
            let angle = Double.pi + (1 - t) * 1.6 * 2 * .pi
            let distance = radius * (0.13 + 0.87 * pow(t, 1.25))
            return CGPoint(x: center.x + distance * cos(angle), y: center.y + distance * sin(angle))
        }
        let u = t - 1, x = center.x - radius, y = center.y
        let weights = [pow(1 - u, 3), 3 * u * pow(1 - u, 2), 3 * u * u * (1 - u), pow(u, 3)]
        let corners = [(x, y), (x, y + 170), (x + 30, y + 320), (x + 128, y + 450)]
        return zip(weights, corners).reduce(.zero) { CGPoint(x: $0.x + $1.0 * $1.1.0, y: $0.y + $1.0 * $1.1.1) }
    }

    /// Points away from the curl's center.
    private func normal(_ t: Double) -> CGPoint {
        let before = point(max(t - 0.001, 0)), after = point(min(t + 0.001, 2))
        let dx = after.x - before.x, dy = after.y - before.y, length = hypot(dx, dy)
        return CGPoint(x: -dy / length, y: dx / length)
    }
}
