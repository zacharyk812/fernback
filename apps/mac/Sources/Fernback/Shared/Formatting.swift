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
