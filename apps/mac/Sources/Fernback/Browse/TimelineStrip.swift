import FernbackKit
import SwiftUI

/// Every backup side by side, oldest first. Drag across it to move through time.
struct TimelineStrip: View {
    let browser: BrowserModel
    let now: Date

    var body: some View {
        VStack(spacing: 6) {
            HStack {
                Button("Earlier Backup", systemImage: "chevron.backward") { browser.step(-1) }
                    .disabled(!browser.canStep(-1))
                Text(title)
                    .font(.headline)
                    .monospacedDigit()
                    .frame(minWidth: 190)
                    .contentTransition(.numericText())
                Button("Later Backup", systemImage: "chevron.forward") { browser.step(1) }
                    .disabled(!browser.canStep(1))
            }
            .labelStyle(.iconOnly)
            .buttonStyle(.borderless)
            .frame(maxWidth: .infinity)
            .overlay(alignment: .trailing) {
                Button("Latest Backup") { browser.snapshotID = nil }
                    .controlSize(.small)
                    .disabled(browser.isLatest)
            }
            TimelineTrack(browser: browser, now: now, marked: browser.changedSnapshotIDs)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .background(.bar)
        .overlay(alignment: .top) { Divider() }
    }

    private var title: String { browser.snapshot?.time.finderStyle ?? "" }
}

struct TimelineTrack: View {
    let browser: BrowserModel
    let now: Date
    /// Backups to put a dot under.
    var marked: Set<String> = []
    @State private var width = 0.0

    private var snapshots: [Snapshot] { browser.snapshots }

    var body: some View {
        let current = browser.snapshot?.id
        Canvas { context, size in
            guard !snapshots.isEmpty else { return }
            let step = size.width / Double(snapshots.count)
            var labelEnd = -Double.infinity
            for (index, snapshot) in snapshots.enumerated() {
                let x = step * (Double(index) + 0.5)
                let startsDay = index == 0
                    || !Calendar.current.isDate(snapshot.time, inSameDayAs: snapshots[index - 1].time)
                let isCurrent = snapshot.id == current
                let height = isCurrent ? 30.0 : startsDay ? 20 : 12
                let thickness = isCurrent ? 4.0 : min(max(step * 0.4, 1), 2)
                let bar = CGRect(x: x - thickness / 2, y: 34 - height, width: thickness, height: height)
                context.fill(
                    Path(roundedRect: bar, cornerRadius: thickness / 2),
                    with: isCurrent ? .style(.tint) : .style(startsDay ? .secondary : .tertiary)
                )
                if marked.contains(snapshot.id) {
                    let dot = CGRect(x: x - 2.5, y: 38, width: 5, height: 5)
                    context.fill(Path(ellipseIn: dot), with: .style(.tint))
                }
                guard startsDay else { continue }
                let label = context.resolve(Text(day(snapshot.time)).font(.caption).foregroundStyle(.secondary))
                let labelSize = label.measure(in: size)
                let left = min(max(x - labelSize.width / 2, 0), size.width - labelSize.width)
                guard left > labelEnd + 14 else { continue }
                context.draw(label, at: CGPoint(x: left, y: 46), anchor: .topLeading)
                labelEnd = left + labelSize.width
            }
        }
        .frame(height: 62)
        .contentShape(.rect)
        .onGeometryChange(for: Double.self) { $0.size.width } action: { width = $0 }
        .gesture(DragGesture(minimumDistance: 0).onChanged { pick(at: $0.location.x) })
        .accessibilityElement()
        .accessibilityLabel("Backup time")
        .accessibilityValue(browser.snapshot?.time.finderStyle ?? "")
        .accessibilityAdjustableAction { direction in
            browser.step(direction == .increment ? 1 : -1)
        }
    }

    private func pick(at x: Double) {
        guard width > 0, !snapshots.isEmpty else { return }
        let index = Int(x / width * Double(snapshots.count))
        browser.snapshotID = snapshots[min(max(index, 0), snapshots.count - 1)].id
    }

    private func day(_ date: Date) -> String {
        if Calendar.current.isDate(date, inSameDayAs: now) { return "Today" }
        return date.formatted(.dateTime.day().month(.abbreviated))
    }
}
