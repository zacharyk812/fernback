import Foundation

/// Talks to the real agent. Each request gets its own connection, so a slow one never blocks another.
public struct SocketClient: AgentClient {
    private let socket: URL
    private let patience: Duration

    /// `patience` is how long to wait for answers that should be quick.
    public init(home: URL, patience: Duration = .seconds(20)) {
        socket = home.appending(path: "agent.sock")
        self.patience = patience
    }

    public func statusUpdates() -> AsyncThrowingStream<AgentStatus, any Error> {
        AsyncThrowingStream(bufferingPolicy: .bufferingNewest(1)) { updates in
            let task = Task {
                let connection = LineConnection(socket: socket)
                await withTaskCancellationHandler {
                    do {
                        updates.yield(try await ask(connection, "subscribe", NoParams?.none, within: patience))
                        while true {
                            let line = try await connection.readLine()
                            updates.yield(try Wire.decode(StatusNotification.self, from: line).params)
                        }
                    } catch {
                        updates.finish(throwing: error)
                    }
                } onCancel: {
                    connection.close()
                }
                connection.close()
            }
            updates.onTermination = { _ in task.cancel() }
        }
    }

    public func setUp(
        repo: String, sources: [String], password: String, useExisting: Bool
    ) async throws -> AgentStatus {
        let params = SetUpParams(repo: repo, sources: sources, password: password, useExisting: useExisting)
        return try await call("setup", params, within: nil)
    }

    public func changeSettings(sources: [String], excludes: [String]) async throws -> AgentStatus {
        try await call("settings", SettingsParams(sources: sources, excludes: excludes))
    }

    public func backUpNow() async throws {
        let _: Empty = try await call("backup", NoParams?.none)
    }

    public func testRestore() async throws {
        let _: Empty = try await call("test", NoParams?.none)
    }

    public func snapshots() async throws -> [Snapshot] {
        try await call("snapshots", NoParams?.none)
    }

    public func list(_ path: String, snapshot: String?) async throws -> [Entry] {
        try await call("list", VersionParams(path: path, snapshot: snapshot))
    }

    public func history(of path: String) async throws -> [Entry] {
        try await call("history", PathParams(path: path))
    }

    public func search(_ text: String, limit: Int) async throws -> [Entry] {
        try await call("search", SearchParams(text: text, limit: limit))
    }

    public func recent(in folder: String, limit: Int) async throws -> [Entry] {
        try await call("recent", RecentParams(path: folder, limit: limit))
    }

    public func size(of folder: String) async throws -> FolderSize {
        try await call("size", SizeParams(path: folder))
    }

    public func restore(_ path: String, snapshot: String?, into folder: URL) async throws -> URL {
        let params = VersionParams(path: path, snapshot: snapshot, target: folder.path)
        let restored: RestoredPath = try await call("restore", params, within: nil)
        return URL(filePath: restored.path)
    }

    private func call<Result: Decodable & Sendable>(
        _ method: String, _ params: (some Encodable & Sendable)?
    ) async throws -> Result {
        try await call(method, params, within: patience)
    }

    private func call<Result: Decodable & Sendable>(
        _ method: String, _ params: (some Encodable & Sendable)?, within limit: Duration?
    ) async throws -> Result {
        let connection = LineConnection(socket: socket)
        defer { connection.close() }
        return try await ask(connection, method, params, within: limit)
    }

    /// Closing the connection is what makes a waiting read give up, on time-out or cancellation.
    private func ask<Result: Decodable & Sendable>(
        _ connection: LineConnection, _ method: String, _ params: (some Encodable & Sendable)?, within limit: Duration?
    ) async throws -> Result {
        let request = try Wire.encode(Request(method: method, params: params))
        return try await withThrowingTaskGroup(of: Result.self) { group in
            group.addTask {
                try await withTaskCancellationHandler {
                    try await connection.open()
                    try await connection.send(request)
                    let reply = try Wire.decode(Reply<Result>.self, from: try await connection.readLine())
                    if let error = reply.error {
                        throw AgentError.refused(code: error.code, message: error.message)
                    }
                    guard let result = reply.result else { throw AgentError.badReply }
                    return result
                } onCancel: {
                    connection.close()
                }
            }
            if let limit {
                group.addTask {
                    try await Task.sleep(for: limit)
                    throw AgentError.notResponding
                }
            }
            defer { group.cancelAll() }
            do {
                return try await group.next()!
            } catch {
                try Task.checkCancellation()
                throw error
            }
        }
    }
}
