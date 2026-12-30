import AppKit
import FernbackKit
import Observation

/// Gets files back: into a folder, or a temporary copy to look at.
@Observable
final class Restorer {
    enum Activity: Equatable {
        case restoring(String)
        case preparingPreview(String)
        case restored(names: String, places: [URL])
    }

    let temporary: TemporaryFolders
    private(set) var activity: Activity?
    var failure: String?
    /// The file in Quick Look. Its copy is deleted once the panel closes.
    var previewed: URL? {
        didSet {
            if let oldValue, oldValue != previewed { temporary.remove(oldValue.deletingLastPathComponent()) }
        }
    }

    private let client: any AgentClient
    private var previewTask: Task<Void, Never>?

    init(client: any AgentClient, temporary: TemporaryFolders = TemporaryFolders()) {
        self.client = client
        self.temporary = temporary
    }

    var isRestoring: Bool {
        if case .restoring = activity { true } else { false }
    }

    func restore(_ entries: [Entry]) {
        guard !entries.isEmpty, !isRestoring else { return }
        // The agent picks a free name in a folder, so asking for a file name would promise too much.
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.canCreateDirectories = true
        panel.prompt = "Restore"
        panel.message = "Choose where to put \(Self.names(entries)). Nothing there will be replaced."
        panel.begin { response in
            guard response == .OK, let folder = panel.url else { return }
            Task { await self.restore(entries, into: { _ in folder }) }
        }
    }

    func restoreToOriginalFolder(_ entries: [Entry]) {
        guard !entries.isEmpty, !isRestoring else { return }
        Task { await restore(entries, into: { URL(filePath: $0.folder) }) }
    }

    func restore(_ entries: [Entry], into folder: (Entry) -> URL) async {
        activity = .restoring(Self.names(entries))
        var places: [URL] = []
        do {
            for entry in entries {
                let folder = folder(entry)
                guard FileManager.default.fileExists(atPath: folder.path) else {
                    throw CocoaError(.fileNoSuchFile, userInfo: [
                        NSLocalizedDescriptionKey: "The folder \(folder.path.friendlyPath) no longer exists. "
                            + "Use Restore to choose another place.",
                    ])
                }
                places.append(try await client.restore(entry.path, snapshot: entry.snapshot, into: folder))
            }
        } catch {
            failure = error.localizedDescription
        }
        activity = places.isEmpty ? nil : .restored(names: Self.names(places.map(\.lastPathComponent)), places: places)
    }

    func dismiss() {
        guard !isRestoring else { return }
        previewTask?.cancel()
        activity = nil
    }

    func preview(_ entry: Entry) {
        guard entry.kind == .file, !isRestoring else { return }
        previewTask?.cancel()
        previewTask = Task {
            activity = .preparingPreview(entry.name)
            do {
                let copy = try await temporaryCopy(of: entry)
                if Task.isCancelled {
                    temporary.remove(copy.deletingLastPathComponent())
                } else {
                    previewed = copy
                }
            } catch {
                if !Task.isCancelled { failure = error.localizedDescription }
            }
            if activity == .preparingPreview(entry.name) { activity = nil }
        }
    }

    func temporaryCopy(of entry: Entry) async throws -> URL {
        let folder = try temporary.make()
        do {
            return try await client.restore(entry.path, snapshot: entry.snapshot, into: folder)
        } catch {
            temporary.remove(folder)
            throw error
        }
    }

    private static func names(_ entries: [Entry]) -> String { names(entries.map(\.name)) }

    private static func names(_ names: [String]) -> String {
        names.count == 1 ? "“\(names[0])”" : "\(names.count) items"
    }
}
