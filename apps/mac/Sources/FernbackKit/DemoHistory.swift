import Foundation

/// Answers timeline questions about the demo files, the way the agent's catalog does.
struct DemoHistory: Sendable {
    private struct Version {
        var saved: Date
        var size: Int64
        var first: Int
        var last: Int
    }

    let start: Date
    private(set) var snapshots: [Snapshot]

    init(now: Date) {
        start = now
        let recent = (0..<46).map { Double($0) + 0.4 }
        let daily = (2..<30).map { Double($0) * 24 + 3 }
        let weekly = (5..<19).map { Double($0) * 7 * 24 }
        snapshots = (recent + daily + weekly).sorted(by: >).enumerated().map { index, hours in
            Self.snapshot(index, at: now.addingTimeInterval(-hours * 3600), isFull: hours > 48 || index % 24 == 0)
        }
    }

    mutating func addSnapshot(at time: Date) {
        snapshots.append(Self.snapshot(snapshots.count, at: time, isFull: false))
    }

    func list(_ folder: String, snapshot id: String?) throws -> [Entry] {
        let index = try index(of: id)
        var entries: [String: Entry] = [:]
        for file in DemoFile.all where file.path.hasPrefix(folder + "/") {
            guard let version = versions(of: file).first(where: { $0.first...$0.last ~= index }) else { continue }
            let rest = file.path.dropFirst(folder.count + 1)
            if let slash = rest.firstIndex(of: "/") {
                let path = folder + "/" + rest[..<slash]
                entries[path] = self.folder(path, at: index)
            } else {
                entries[file.path] = entry(file, version, at: index)
            }
        }
        return entries.values.sorted { $0.name < $1.name }
    }

    func history(of path: String) -> [Entry] {
        guard let file = DemoFile.all.first(where: { $0.path == path }) else {
            let isFolder = DemoFile.all.contains { $0.path.hasPrefix(path + "/") }
            return isFolder ? [folder(path, at: snapshots.count - 1)] : []
        }
        return versions(of: file).reversed().map { entry(file, $0, at: $0.last) }
    }

    func search(_ text: String, limit: Int) -> [Entry] {
        let matches = DemoFile.all.compactMap { file -> Entry? in
            guard (file.path as NSString).lastPathComponent.localizedCaseInsensitiveContains(text) else { return nil }
            return history(of: file.path).first
        }
        return Array(matches.prefix(limit))
    }

    func files(under path: String, snapshot id: String?) throws -> [Entry] {
        let index = try index(of: id)
        return DemoFile.all.filter { $0.path == path || $0.path.hasPrefix(path + "/") }.compactMap { file in
            versions(of: file).first { $0.first...$0.last ~= index }.map { entry(file, $0, at: index) }
        }
    }

    private func index(of id: String?) throws -> Int {
        guard let id else { return snapshots.count - 1 }
        guard let index = snapshots.firstIndex(where: { $0.id == id }) else {
            throw AgentError.refused(code: -32000, message: "That backup no longer exists.")
        }
        return index
    }

    private func versions(of file: DemoFile) -> [Version] {
        let saved = file.versions.map { start.addingTimeInterval(-$0.hoursAgo * 3600) }
        let ends = saved.dropFirst() + [file.deletedHoursAgo.map { start.addingTimeInterval(-$0 * 3600) } ?? .distantFuture]
        return zip(file.versions, zip(saved, ends)).compactMap { version, span in
            guard let first = snapshots.firstIndex(where: { $0.time >= span.0 }),
                  let last = snapshots.lastIndex(where: { $0.time < span.1 }), first <= last else { return nil }
            return Version(saved: span.0, size: version.size, first: first, last: last)
        }
    }

    private func entry(_ file: DemoFile, _ version: Version, at index: Int) -> Entry {
        Entry(
            path: file.path, kind: .file, size: version.size, modified: version.saved,
            first: seen(version.first), last: seen(version.last), snapshot: snapshots[index].id,
            isCurrent: version.last == snapshots.count - 1
        )
    }

    private func folder(_ path: String, at index: Int) -> Entry {
        let inside = DemoFile.all.filter { $0.path.hasPrefix(path + "/") }.flatMap(versions)
        let modified = inside.filter { $0.first <= index }.map(\.saved).max() ?? start
        return Entry(
            path: path, kind: .folder, size: 0, modified: modified,
            first: seen(inside.map(\.first).min() ?? 0), last: seen(snapshots.count - 1),
            snapshot: snapshots[index].id, isCurrent: true
        )
    }

    private func seen(_ index: Int) -> Entry.Seen {
        Entry.Seen(id: snapshots[index].id, time: snapshots[index].time)
    }

    private static func snapshot(_ index: Int, at time: Date, isFull: Bool) -> Snapshot {
        Snapshot(id: String(format: "demo%04d", index), time: time, isFull: isFull)
    }
}
