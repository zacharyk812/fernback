import Foundation

/// The one-line answer to "are my files safe?"
public enum Health: Sendable, Equatable {
    case protected
    case needsAttention
    case noRecentBackup
    case noBackupYet

    public init(_ status: AgentStatus, now: Date) {
        guard status.problems.isEmpty else {
            self = .needsAttention
            return
        }
        guard let last = status.lastBackup else {
            self = .noBackupYet
            return
        }
        // A backup dated well in the future means a clock is wrong, so it proves nothing.
        let age = now.timeIntervalSince(last)
        self = age < 86_400 && age > -300 ? .protected : .noRecentBackup
    }

    public var title: String {
        switch self {
        case .protected: "Your files are protected"
        case .needsAttention: "Your backup needs attention"
        case .noRecentBackup: "No backup in the last day"
        case .noBackupYet: "No backup yet"
        }
    }
}
