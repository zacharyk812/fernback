import Foundation

public struct Snapshot: Decodable, Sendable, Hashable, Identifiable {
    public var id: String
    public var time: Date
    public var isFull: Bool

    public init(id: String, time: Date, isFull: Bool) {
        self.id = id
        self.time = time
        self.isFull = isFull
    }
}

/// How much of a folder is in the latest backup.
public struct FolderSize: Decodable, Sendable, Hashable {
    public var files: Int
    public var bytes: Int64

    public init(files: Int, bytes: Int64) {
        self.files = files
        self.bytes = bytes
    }
}

/// One version of a file or folder.
public struct Entry: Decodable, Sendable, Hashable, Identifiable {
    public enum Kind: String, Decodable, Sendable {
        case file, folder, link, other

        public init(from decoder: any Decoder) throws {
            self = Kind(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .other
        }
    }

    public struct Seen: Decodable, Sendable, Hashable {
        public var id: String
        public var time: Date

        public init(id: String, time: Date) {
            self.id = id
            self.time = time
        }
    }

    public var path: String
    public var name: String
    public var kind: Kind
    public var size: Int64
    public var modified: Date
    public var first: Seen
    public var last: Seen
    public var snapshot: String
    public var isCurrent: Bool

    /// The path, so a selection survives moving through time.
    public var id: String { path }
    public var versionID: String { "\(path)\n\(first.id)" }
    public var folder: String { (path as NSString).deletingLastPathComponent }

    public init(
        path: String, kind: Kind, size: Int64, modified: Date,
        first: Seen, last: Seen, snapshot: String, isCurrent: Bool
    ) {
        self.path = path
        self.name = (path as NSString).lastPathComponent
        self.kind = kind
        self.size = size
        self.modified = modified
        self.first = first
        self.last = last
        self.snapshot = snapshot
        self.isCurrent = isCurrent
    }
}
