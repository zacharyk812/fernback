import Foundation

/// Private temporary folders for previews and drags. Removed when the app quits, or at the next
/// launch if it couldn't.
public struct TemporaryFolders: Sendable {
    private let root: URL
    private let mine: URL

    public init(root: URL = .temporaryDirectory.appending(path: "Fernback Previews")) {
        self.root = root
        mine = root.appending(path: "\(getpid())")
    }

    public func make() throws -> URL {
        let folder = mine.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(
            at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700]
        )
        return folder
    }

    public func remove(_ folder: URL) {
        guard folder.path.hasPrefix(mine.path + "/") else { return }
        try? FileManager.default.removeItem(at: folder)
    }

    public func removeAll() {
        try? FileManager.default.removeItem(at: mine)
    }

    /// Clears what a crashed copy of the app left behind.
    public func removeAbandoned() {
        let folders = (try? FileManager.default.contentsOfDirectory(at: root, includingPropertiesForKeys: nil)) ?? []
        for folder in folders {
            guard let owner = pid_t(folder.lastPathComponent) else { continue }
            if kill(owner, 0) != 0, errno == ESRCH { try? FileManager.default.removeItem(at: folder) }
        }
    }
}
