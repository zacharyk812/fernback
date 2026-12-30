import FernbackKit
import SwiftUI

/// Every backup, grouped by day.
struct TimelineDates: View {
    @Bindable var browser: BrowserModel
    let now: Date

    var body: some View {
        let changed = browser.changedSnapshotIDs
        ScrollViewReader { scroll in
            List(selection: selection) {
                ForEach(BackupDay.group(browser.snapshots)) { day in
                    Section(day.title(now: now)) {
                        ForEach(day.snapshots) { snapshot in
                            row(snapshot, isChanged: changed.contains(snapshot.id))
                                .listRowSeparator(.hidden)
                        }
                    }
                }
            }
            .listStyle(.inset)
            .onChange(of: browser.snapshotID) { _, id in
                if let id { scroll.scrollTo(id, anchor: .center) }
            }
        }
        .accessibilityLabel("Backups")
    }

    private var selection: Binding<String?> {
        Binding { browser.snapshot?.id } set: { if let id = $0 { browser.snapshotID = id } }
    }

    private func row(_ snapshot: Snapshot, isChanged: Bool) -> some View {
        HStack {
            Text(snapshot.time, format: .dateTime.hour().minute()).monospacedDigit()
            if snapshot.id == browser.snapshots.last?.id {
                Text("Latest").foregroundStyle(.secondary)
            }
            Spacer()
            if isChanged {
                Image(systemName: "circle.fill")
                    .font(.system(size: 6))
                    .foregroundStyle(.tint)
                    .help("The selected file changed in this backup")
                    .accessibilityLabel("Selected file changed")
            }
        }
    }
}
