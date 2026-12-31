import Foundation

/// Everything the app can ask the agent. See docs/api.md.
public protocol AgentClient: Sendable {
    /// The status now, then again each time it changes. Fails when the agent goes away.
    func statusUpdates() -> AsyncThrowingStream<AgentStatus, any Error>
    /// `useExisting` carries on with a backup that's already in `repo`.
    func setUp(repo: String, sources: [String], password: String, useExisting: Bool) async throws -> AgentStatus
    func changeSettings(sources: [String], excludes: [String]) async throws -> AgentStatus
    func backUpNow() async throws
    func testRestore() async throws
    func snapshots() async throws -> [Snapshot]
    func list(_ path: String, snapshot: String?) async throws -> [Entry]
    func history(of path: String) async throws -> [Entry]
    func search(_ text: String, limit: Int) async throws -> [Entry]
    /// The files below a folder that changed last, newest first.
    func recent(in folder: String, limit: Int) async throws -> [Entry]
    func size(of folder: String) async throws -> FolderSize
    /// Returns where it was restored to. Never overwrites.
    func restore(_ path: String, snapshot: String?, into folder: URL) async throws -> URL
}

public enum AgentError: LocalizedError, Equatable {
    case notRunning
    case notResponding
    case badReply
    case refused(code: Int, message: String)

    /// The agent is busy, or still putting the timeline together. Worth asking again soon.
    public var isBusy: Bool {
        if case .refused(code: -32001, _) = self { true } else { false }
    }

    /// The folder chosen in setup already has a backup.
    public var isExistingBackup: Bool {
        if case .refused(code: -32003, _) = self { true } else { false }
    }

    public var errorDescription: String? {
        switch self {
        case .notRunning: "The background agent isn’t running."
        case .notResponding: "The background agent isn’t responding."
        case .badReply: "The background agent sent a reply that Fernback doesn’t understand."
        case .refused(_, let message): message
        }
    }
}

/// Asks again every so often while the agent is busy, until it answers or the task is cancelled.
/// `onWait` runs each time it has to wait.
public func whenReady<Value>(
    isolation: isolated (any Actor)? = #isolation, retryAfter pause: Duration = .seconds(2),
    onWait: () -> Void = {}, _ ask: () async throws -> Value
) async throws -> Value {
    while true {
        do {
            return try await ask()
        } catch let error as AgentError where error.isBusy {
            onWait()
            try await Task.sleep(for: pause)
        }
    }
}
