import Foundation

/// Backups from one calendar day, newest first.
public struct BackupDay: Sendable, Equatable, Identifiable {
    public var date: Date
    public var snapshots: [Snapshot]

    public var id: Date { date }

    /// Newest day first.
    public static func group(_ snapshots: [Snapshot], calendar: Calendar = .current) -> [BackupDay] {
        Dictionary(grouping: snapshots) { calendar.startOfDay(for: $0.time) }
            .map { BackupDay(date: $0, snapshots: $1.sorted { $0.time > $1.time }) }
            .sorted { $0.date > $1.date }
    }

    public func title(now: Date, calendar: Calendar = .current) -> String {
        if calendar.isDate(date, inSameDayAs: now) { return "Today" }
        if let yesterday = calendar.date(byAdding: .day, value: -1, to: now),
           calendar.isDate(date, inSameDayAs: yesterday) { return "Yesterday" }
        let isThisYear = calendar.isDate(date, equalTo: now, toGranularity: .year)
        return date.formatted(isThisYear
            ? .dateTime.weekday(.wide).day().month(.wide)
            : .dateTime.day().month(.wide).year())
    }
}
