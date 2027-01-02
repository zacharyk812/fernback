import FernbackKit
import SwiftUI

/// What's in the latest backup, at a glance.
@Observable
final class Digest {
    private(set) var recent: [Entry] = []
    /// By folder. One with nothing backed up yet is missing.
    private(set) var sizes: [String: FolderSize] = [:]

    private let client: any AgentClient

    init(client: any AgentClient) {
        self.client = client
    }

    /// This is extra, so if something can't be loaded, it's left out rather than reported.
    func load(folders: [String]) async {
        var recent: Set<Entry> = []
        var sizes: [String: FolderSize] = [:]
        for folder in folders {
            if let found = try? await whenReady({ try await client.recent(in: folder, limit: Self.limit) }) {
                recent.formUnion(found)
            }
            if let size = try? await whenReady({ try await client.size(of: folder) }), size.files > 0 {
                sizes[folder] = size
            }
            guard !Task.isCancelled else { return }
        }
        self.recent = Array(recent.sorted { $0.modified > $1.modified }.prefix(Self.limit))
        self.sizes = sizes
    }

    private static let limit = 7
}
