import SwiftUI

/// Fernback's logo, from `brand/mark.svg`. It can be drawn partly grown.
struct Frond: View {
    var growth: Double = 1

    var body: some View {
        FrondShape(growth: growth)
            .aspectRatio(1, contentMode: .fit)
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
            // Drawn from the clock, since an animation would also move the frond whenever its layout changes.
            TimelineView(.animation(minimumInterval: 1 / 30)) { Frond(growth: Self.growth(at: $0.date)) }
        } else {
            Frond(growth: growth).animation(reduceMotion ? nil : .smooth(duration: 0.8), value: growth)
        }
    }
}

private extension GrowingFrond {
    /// Grows for 2.6 seconds, then draws back in 0.9.
    static func growth(at date: Date) -> Double {
        let time = date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 3.5)
        let part = time < 2.6 ? time / 2.6 : (3.5 - time) / 0.9
        return 0.3 + 0.7 * part * part * (3 - 2 * part)
    }
}

extension NSImage {
    /// A template, so the menu bar and the sidebar color it.
    static func frond(size: CGFloat) -> NSImage {
        let image = NSImage(size: NSSize(width: size, height: size), flipped: true) { rect in
            guard let context = NSGraphicsContext.current?.cgContext else { return false }
            let pixels = size * abs(context.userSpaceToDeviceSpaceTransform.a)
            let frond = FrondShape(isSmall: pixels < 30).path(in: rect.insetBy(dx: size / 36, dy: size / 36))
            context.addPath(frond.cgPath)
            context.fillPath()
            return true
        }
        image.isTemplate = true
        return image
    }
}
