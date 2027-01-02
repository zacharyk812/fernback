import Foundation

/// A backup worth jumping to.
public struct Moment: Identifiable, Equatable, Sendable {
    public var name: String
    public var snapshot: Snapshot
    public var id: String { snapshot.id }

    /// The latest backup, the last ones from at least a day, a week, and a month ago, and the oldest.
    public static func all(in snapshots: [Snapshot], now: Date, calendar: Calendar = .current) -> [Moment] {
        guard let latest = snapshots.last, let oldest = snapshots.first else { return [] }
        var moments = [Moment(name: "Latest Backup", snapshot: latest)]
        let steps: [(String, Calendar.Component, Int)] = [
            ("A Day Ago", .day, 1), ("A Week Ago", .day, 7), ("A Month Ago", .month, 1),
        ]
        for (name, unit, count) in steps {
            guard let time = calendar.date(byAdding: unit, value: -count, to: now),
                  let snapshot = snapshots.last(where: { $0.time <= time }),
                  snapshot != oldest, snapshot != moments.last?.snapshot else { continue }
            moments.append(Moment(name: name, snapshot: snapshot))
        }
        if oldest != latest { moments.append(Moment(name: "Oldest Backup", snapshot: oldest)) }
        return moments
    }
}
