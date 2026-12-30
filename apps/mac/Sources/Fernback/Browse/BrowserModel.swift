import FernbackKit
import SwiftUI

/// Where and when the user is looking.
@Observable
final class BrowserModel {
    /// Everything a file listing depends on.
    struct Place: Hashable {
        var folder: String?
        var snapshotID: String?
        var latestID: String?
    }

    var roots: [String] = []
    private(set) var folder: String?
    private var earlier: [String] = []
    private var later: [String] = []

    private(set) var snapshots: [Snapshot] = []
    /// Nil follows the latest backup.
    var snapshotID: String? {
        didSet { if snapshotID != nil, snapshotID == snapshots.last?.id { snapshotID = nil } }
    }

    private(set) var entries: [Entry] = []
    private(set) var isLoaded = false
    private(set) var problem: String?
    /// The agent is still putting the timeline together.
    private(set) var isPreparing = false
    var selection: Set<String> = []
    var sortOrder = [KeyPathComparator(\Entry.name, comparator: .localizedStandard)] {
        didSet { entries.sort(using: sortOrder); results?.sort(using: sortOrder) }
    }

    /// Versions of the one selected file, newest first.
    private(set) var versions: [Entry] = []

    var searchText = ""
    var isSearchFieldActive = false
    private(set) var results: [Entry]?

    private let client: any AgentClient

    init(client: any AgentClient) {
        self.client = client
    }

    var isSearching: Bool { !searchText.trimmingCharacters(in: .whitespaces).isEmpty }
    var shown: [Entry] { isSearching ? results ?? [] : entries }
    var selectedVersions: [Entry] { shown.filter { selection.contains($0.id) } }
    var selectedPath: String? { selection.count == 1 ? selection.first : nil }

    // MARK: Folders

    var canGoBack: Bool { !earlier.isEmpty }
    var canGoForward: Bool { !later.isEmpty }
    var canGoUp: Bool { folder != nil && folder != root }

    var root: String? {
        guard let folder else { return nil }
        return roots.filter { folder == $0 || folder.hasPrefix($0 + "/") }.max { $0.count < $1.count }
            ?? "/" + (folder.split(separator: "/").first ?? "")
    }

    /// Folders from the root to here.
    var trail: [String] {
        guard var path = folder, let root else { return [] }
        var trail = [path]
        while path != root, path != "/" {
            path = (path as NSString).deletingLastPathComponent
            trail.insert(path, at: 0)
        }
        return trail
    }

    func open(_ path: String, selecting selected: String? = nil) {
        searchText = ""
        selection = selected.map { [$0] } ?? []
        guard path != folder else { return }
        if let folder { earlier.append(folder) }
        later = []
        folder = path
    }

    func goBack() { travel(from: &earlier, to: &later) }
    func goForward() { travel(from: &later, to: &earlier) }

    func goUp() {
        guard canGoUp, let folder else { return }
        open((folder as NSString).deletingLastPathComponent, selecting: folder)
    }

    private func travel(from: inout [String], to: inout [String]) {
        guard let next = from.popLast() else { return }
        if let folder { to.append(folder) }
        folder = next
        selection = []
    }

    // MARK: Time

    /// The backup on screen.
    var snapshot: Snapshot? { snapshots.first { $0.id == snapshotID } ?? snapshots.last }
    var isLatest: Bool { snapshotID == nil }

    private var index: Int? { snapshots.firstIndex { $0.id == snapshot?.id } }

    func canStep(_ offset: Int) -> Bool { index.map { snapshots.indices.contains($0 + offset) } ?? false }

    func step(_ offset: Int) {
        guard let index, canStep(offset) else { return }
        snapshotID = snapshots[index + offset].id
    }

    /// Backups in which the selected file was new or changed.
    var changedSnapshotIDs: Set<String> { Set(versions.map(\.first.id)) }

    // MARK: Loading

    var place: Place { Place(folder: folder, snapshotID: snapshotID, latestID: snapshots.last?.id) }

    /// Before the first backup, the agent answers with an error. An existing backup from another
    /// computer may already have a timeline, though, so keep asking.
    func loadSnapshots(hasBackups: Bool = true) async {
        var answer = await load { try await $0.snapshots() }
        while answer == nil, !hasBackups, !Task.isCancelled {
            problem = nil
            guard (try? await Task.sleep(for: .seconds(2))) != nil else { return }
            answer = await load { try await $0.snapshots() }
        }
        guard let loaded = answer else { return }
        snapshots = loaded
        // A backup on screen may have been cleaned up.
        if let snapshotID, !loaded.contains(where: { $0.id == snapshotID }) { self.snapshotID = nil }
    }

    func loadFolder() async {
        guard let folder, !snapshots.isEmpty else {
            entries = []
            return
        }
        let snapshotID = snapshotID
        guard let loaded = await load({ try await $0.list(folder, snapshot: snapshotID) }) else {
            // Never leave another folder's files on screen.
            if !Task.isCancelled { entries = [] }
            return
        }
        entries = loaded.sorted(using: sortOrder)
        isLoaded = true
    }

    func loadVersions() async {
        guard let path = selectedPath else {
            versions = []
            return
        }
        versions = await load { try await $0.history(of: path) } ?? []
    }

    func search() async {
        let text = searchText.trimmingCharacters(in: .whitespaces)
        guard !text.isEmpty else {
            results = nil
            return
        }
        // Wait for a pause in typing.
        guard (try? await Task.sleep(for: .milliseconds(150))) != nil else { return }
        results = await load { try await $0.search(text, limit: 200) }?.sorted(using: sortOrder) ?? results
    }

    private func load<Value>(_ get: (any AgentClient) async throws -> Value) async -> Value? {
        do {
            let value = try await whenReady {
                isPreparing = true
                problem = nil
            } _: {
                try await get(client)
            }
            // An answer to an old question must not replace a newer one.
            guard !Task.isCancelled else { return nil }
            problem = nil
            isPreparing = false
            return value
        } catch {
            if !Task.isCancelled {
                problem = error.localizedDescription
                isPreparing = false
            }
            return nil
        }
    }
}
