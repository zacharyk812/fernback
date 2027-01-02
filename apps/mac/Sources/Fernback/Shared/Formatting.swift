import FernbackKit
import SwiftUI
import UniformTypeIdentifiers

extension Date {
    func ago(from now: Date) -> String {
        now.timeIntervalSince(self) < 60 ? "just now" : relative(to: now)
    }

    func ahead(from now: Date) -> String {
        timeIntervalSince(now) < 60 ? "soon" : relative(to: now)
    }

    private func relative(to now: Date) -> String {
        let formatter = RelativeDateTimeFormatter()
        formatter.unitsStyle = .full
        return formatter.localizedString(for: self, relativeTo: now)
    }

    /// The time if it's today, or else the day: "14:02", "28 Dec". With the year once the day alone could mislead.
    func briefly(from now: Date) -> String {
        let calendar = Calendar.current
        if calendar.isDate(self, inSameDayAs: now) { return formatted(date: .omitted, time: .shortened) }
        if abs(now.timeIntervalSince(self)) < 330 * 86_400 {
            return formatted(.dateTime.day().month(.abbreviated))
        }
        return formatted(.dateTime.day().month(.abbreviated).year())
    }

    /// Like Finder: "Today at 14:02", "28 December 2026 at 09:10".
    var finderStyle: String {
        let formatter = DateFormatter()
        formatter.dateStyle = .medium
        formatter.timeStyle = .short
        formatter.doesRelativeDateFormatting = true
        return formatter.string(from: self)
    }
}

extension Int64 {
    var fileSize: String { formatted(.byteCount(style: .file)) }
}

extension String {
    var lastPathName: String { (self as NSString).lastPathComponent }

    /// A symbol for one of the home folder's usual folders, like Finder's.
    var folderSymbol: String {
        if self == NSHomeDirectory() { return "house" }
        return switch lastPathName {
        case "Desktop": "menubar.dock.rectangle"
        case "Documents": "doc"
        case "Downloads": "arrow.down.circle"
        case "Pictures": "photo"
        case "Music": "music.note"
        case "Movies": "film"
        default: "folder"
        }
    }

    /// The path with the home folder as "~".
    var friendlyPath: String { (self as NSString).abbreviatingWithTildeInPath }

    /// "Backup" for "/Volumes/Backup/Fernback".
    var driveName: String {
        let parts = split(separator: "/")
        return parts.first == "Volumes" && parts.count > 1 ? String(parts[1]) : friendlyPath
    }
}

extension Entry {
    private var type: UTType {
        switch kind {
        case .folder: .folder
        case .link: .symbolicLink
        case .file, .other: UTType(filenameExtension: (name as NSString).pathExtension) ?? .data
        }
    }

    var icon: NSImage { NSWorkspace.shared.icon(for: type) }

    var kindName: String {
        switch kind {
        case .folder: "Folder"
        case .link: "Alias"
        case .file, .other: type.localizedDescription ?? "Document"
        }
    }

    var sizeText: String { kind == .file ? size.fileSize : "--" }
}

extension AgentStatus.Progress {
    /// Rounded down, so it never says 100% while there's still work.
    var percent: String? { fraction.map { min(Int($0 * 100), 99).formatted(.percent) } }

    var summary: String {
        guard let totalBytes else { return "\(files.formatted()) \(files == 1 ? "file" : "files") checked so far" }
        let amount = "\(bytes.fileSize) of \(totalBytes.fileSize)"
        return secondsLeft.map { "\(amount), \(Self.timeLeft($0))" } ?? amount
    }

    /// Rough on purpose, since the guess is.
    static func timeLeft(_ seconds: Int) -> String {
        let minutes = (Double(seconds) / 60).rounded()
        if seconds < 60 { return "less than a minute left" }
        if minutes < 5 { return minutes == 1 ? "about 1 minute left" : "about \(Int(minutes)) minutes left" }
        if minutes <= 90 { return "about \(Int((minutes / 5).rounded()) * 5) minutes left" }
        return "about \(Int((minutes / 60).rounded())) hours left"
    }
}

extension AgentStatus {
    var driveUse: Double? {
        guard isConnected, let driveFree, let driveTotal, driveTotal > 0 else { return nil }
        return min(max(1 - Double(driveFree) / Double(driveTotal), 0), 1)
    }

    var isDriveNearlyFull: Bool { driveUse.map { $0 > 0.9 } ?? false }
}
