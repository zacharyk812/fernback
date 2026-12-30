import SwiftUI

nonisolated struct FrondShape: Shape {
    var growth: Double = 1
    /// Fewer, larger leaves, for sizes where the full logo turns gray.
    var isSmall = false

    var animatableData: Double {
        get { growth }
        set { growth = newValue }
    }

    func path(in rect: CGRect) -> Path {
        let grown = min(max(growth, 0.02), 1)
        var path = stem(to: grown)
        if isSmall {
            path = path.union(path.strokedPath(StrokeStyle(lineWidth: 2.5, lineJoin: .round)))
            for (index, size) in Self.smallLeaves { add(Self.leaves[index], to: &path, size: size) }
        } else {
            for leaf in Self.leaves { add(leaf, to: &path, grown: grown) }
        }
        let scale = min(rect.width, rect.height) / 100
        return path.applying(
            CGAffineTransform(translationX: rect.midX, y: rect.midY)
                .scaledBy(x: scale, y: scale)
                .translatedBy(x: -50, y: -50)
        )
    }

    /// Follows both edges up to the tip, which is round at any length.
    private func stem(to grown: Double) -> Path {
        let position = grown * Double(Self.stem.count - 1)
        let whole = min(Int(position), Self.stem.count - 2)
        let from = Self.stem[whole], to = Self.stem[whole + 1]
        func mix(_ a: Double, _ b: Double) -> Double { a + (b - a) * (position - Double(whole)) }
        let tip = (mix(from.0, to.0), mix(from.1, to.1), mix(from.2, to.2), mix(from.3, to.3))
        let edges = Self.stem[...whole] + [tip]
        let foot = Self.stem[0]

        var path = Path()
        path.addLines(edges.map { CGPoint(x: $0.0, y: $0.1) })
        addCap(to: &path, from: CGPoint(x: tip.0, y: tip.1), to: CGPoint(x: tip.2, y: tip.3))
        for edge in edges.reversed() { path.addLine(to: CGPoint(x: edge.2, y: edge.3)) }
        addCap(to: &path, from: CGPoint(x: foot.2, y: foot.3), to: CGPoint(x: foot.0, y: foot.1))
        path.closeSubpath()
        return path
    }

    private func addCap(to path: inout Path, from: CGPoint, to: CGPoint) {
        let start = Angle(radians: atan2(from.y - to.y, from.x - to.x))
        path.addArc(
            center: CGPoint(x: (from.x + to.x) / 2, y: (from.y + to.y) / 2),
            radius: hypot(from.x - to.x, from.y - to.y) / 2,
            startAngle: start, endAngle: start + .degrees(180), clockwise: false
        )
    }

    /// A leaf opens from its base once the stem has grown past it.
    private func add(_ leaf: [Double], to path: inout Path, grown: Double) {
        let height = (100 - leaf[1]) / 90
        let size = min(max((grown - height * 0.85) / 0.15, 0), 1)
        if size > 0 { add(leaf, to: &path, size: size) }
    }

    private func add(_ leaf: [Double], to path: inout Path, size: Double) {
        let points = stride(from: 0, to: leaf.count, by: 2).map { index in
            CGPoint(x: leaf[0] + (leaf[index] - leaf[0]) * size, y: leaf[1] + (leaf[index + 1] - leaf[1]) * size)
        }
        path.move(to: points[0])
        for index in stride(from: 1, to: points.count, by: 3) {
            path.addCurve(to: points[index + 2], control1: points[index], control2: points[index + 1])
        }
        path.closeSubpath()
    }

    /// The left and right edge of the stem from the foot up, as left x and y, then right x and y.
    private static let stem: [(Double, Double, Double, Double)] = [
        (28.44, 98.67, 33.6, 100),
        (30.23, 92.22, 35.15, 93.57),
        (32.22, 85.79, 36.89, 87.23),
        (34.42, 79.43, 38.82, 80.94),
        (36.8, 73.14, 40.95, 74.71),
        (39.38, 66.94, 43.27, 68.55),
        (42.15, 60.82, 45.79, 62.46),
        (45.11, 54.79, 48.49, 56.44),
        (48.25, 48.86, 51.38, 50.52),
        (51.57, 43.03, 54.46, 44.68),
        (55.06, 37.31, 57.71, 38.93),
        (58.73, 31.71, 61.15, 33.29),
        (62.58, 26.22, 64.76, 27.75),
        (66.58, 20.86, 68.54, 22.32),
        (70.75, 15.63, 72.49, 17.01),
        (75.07, 10.55, 76.61, 11.81),
    ]

    /// Which leaves a small frond keeps, and how much larger they are.
    private static let smallLeaves = [(0, 1.05), (1, 1.1), (4, 1.2), (5, 1.1), (8, 1.3), (9, 1.2), (10, 1.0)]

    /// Each leaf's base, then its two curves as in SVG.
    private static let leaves: [[Double]] = [
        [35.05, 75.72, 25.28, 78.55, 12.65, 66.17, 12.04, 49, 28.93, 52.14, 39.3, 66.48, 35.05, 75.72],
        [40.62, 77.68, 43.11, 67.82, 60.17, 63.15, 75.3, 71.28, 64.07, 84.28, 46.47, 86.01, 40.62, 77.68],
        [43.01, 56.93, 32.76, 58.19, 22.03, 43.71, 24.11, 26.37, 40.55, 32.25, 48.72, 48.32, 43.01, 56.93],
        [48.17, 59.3, 50.99, 49.37, 68.51, 45.13, 83.67, 53.81, 71.84, 66.66, 53.86, 67.91, 48.17, 59.3],
        [51.65, 40.73, 42.52, 40.72, 35.15, 27.24, 39.37, 12.7, 52.93, 19.46, 57.83, 34.02, 51.65, 40.73],
        [56.39, 43.42, 58.97, 34.67, 73.98, 31.38, 86.74, 39.53, 76.44, 50.63, 61.1, 51.24, 56.39, 43.42],
        [60.45, 27.01, 52.99, 26.3, 48.62, 15.45, 53.85, 4.68, 64.1, 10.88, 66.32, 22.36, 60.45, 27.01],
        [64.8, 29.92, 66.85, 22.72, 78.32, 20.4, 87.96, 27.5, 80, 36.45, 68.3, 36.55, 64.8, 29.92],
        [68.97, 15.59, 63.46, 14.79, 61.33, 7.74, 66.39, 1.18, 73.42, 5.58, 73.87, 12.93, 68.97, 15.59],
        [72.96, 18.66, 74.27, 13.24, 81.49, 11.78, 87.55, 17.43, 82.52, 24.01, 75.16, 23.78, 72.96, 18.66],
        [75.84, 11.18, 72.88, 6.38, 76.94, 0.23, 85.28, 0, 86.45, 8.27, 81.07, 13.3, 75.84, 11.18],
    ]
}
