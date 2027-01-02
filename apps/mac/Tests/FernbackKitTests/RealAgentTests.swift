import Foundation
import Testing
@testable import FernbackKit

private let environment = ProcessInfo.processInfo.environment

/// Runs the real agent on made-up files. Needs FERNBACK_AGENT and FERNBACK_RESTIC.
@Suite(.enabled(if: environment["FERNBACK_AGENT"] != nil && environment["FERNBACK_RESTIC"] != nil), .timeLimit(.minutes(1)))
struct RealAgentTests {
    @Test func setsUpBacksUpAndRestores() async throws {
        // Short, because socket paths can't be longer than 103 bytes.
        let base = URL(filePath: "/private/tmp/fernback-\(UUID().uuidString.prefix(8))")
        let home = base.appending(path: "home"), files = base.appending(path: "files")
        let repo = base.appending(path: "repo"), out = base.appending(path: "out")
        for folder in [home, files, out] {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        }
        defer { try? FileManager.default.removeItem(at: base) }
        let note = files.appending(path: "note.txt")
        try Data("one".utf8).write(to: note)
        try Data("bye".utf8).write(to: files.appending(path: "gone soon.txt"))

        let agent = try start(home: home)
        defer { agent.terminate(); agent.waitUntilExit() }
        let client = SocketClient(home: home)
        #expect(try await status(client) { _ in true }.isSetUp == false)
        await #expect(throws: AgentError.self) { try await client.list(files.path, snapshot: nil) }

        let made = try await client.setUp(repo: repo.path, sources: [files.path], password: "test password", useExisting: false)
        #expect(made.isSetUp && made.sources == [files.path])
        let first = try await status(client) { $0.lastBackup != nil && $0.lastProof != nil && $0.phase == .idle }
        #expect(first.problems.isEmpty && first.isConnected && first.driveFree != nil)
        #expect(Health(first, now: .now) == .protected)

        // Snapshot times are whole seconds.
        try await Task.sleep(for: .seconds(1.1))
        try Data("number two".utf8).write(to: note)
        try FileManager.default.removeItem(at: files.appending(path: "gone soon.txt"))
        try await client.backUpNow()
        let old = try #require(first.lastBackup)
        _ = try await status(client) { $0.lastBackup.map { $0 > old } == true && $0.phase == .idle }

        #expect(try await client.snapshots().count == 2)
        let listed = try await client.list(files.path, snapshot: nil)
        #expect(listed.map(\.name) == ["note.txt"])
        let versions = try await client.history(of: note.path)
        #expect(versions.map(\.size) == [10, 3] && versions.map(\.isCurrent) == [true, false])
        #expect(try await client.search("gone", limit: 5).map(\.isCurrent) == [false])
        #expect(try await client.recent(in: files.path, limit: 5).map(\.name) == ["note.txt"])
        #expect(try await client.size(of: files.path) == FolderSize(files: 1, bytes: 10))

        let restored = try await client.restore(note.path, snapshot: versions[1].snapshot, into: out)
        #expect(try String(contentsOf: restored, encoding: .utf8) == "one")
        let again = try await client.restore(note.path, snapshot: versions[0].snapshot, into: out)
        #expect(again != restored)
        #expect(try String(contentsOf: again, encoding: .utf8) == "number two")

        let changed = try await client.changeSettings(sources: [files.path], excludes: ["skip me"])
        #expect(changed.excludes == ["skip me"])
        try await carriesOn(from: base, repo: repo, files: files)
    }

    @Test func remembersToBackUpOnceTheDriveIsBack() async throws {
        let base = URL(filePath: "/private/tmp/fernback-\(UUID().uuidString.prefix(8))")
        let home = base.appending(path: "home"), files = base.appending(path: "files")
        let repo = base.appending(path: "repo"), away = base.appending(path: "away")
        for folder in [home, files] {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        }
        defer { try? FileManager.default.removeItem(at: base) }
        try Data("one".utf8).write(to: files.appending(path: "note.txt"))
        let agent = try start(home: home)
        defer { agent.terminate(); agent.waitUntilExit() }
        let client = SocketClient(home: home)
        _ = try await status(client) { _ in true }
        _ = try await client.setUp(repo: repo.path, sources: [files.path], password: "test password", useExisting: false)
        let first = try await status(client) { $0.lastProof != nil && $0.phase == .idle }

        try FileManager.default.moveItem(at: repo, to: away)
        try await client.backUpNow()
        let waiting = try await status(client) { $0.phase == .waitingForDrive }
        #expect(!waiting.isConnected && waiting.lastBackup == first.lastBackup)
        try FileManager.default.moveItem(at: away, to: repo)
        let old = try #require(first.lastBackup)
        _ = try await status(client) { $0.lastBackup.map { $0 > old } == true }
    }

    /// A second computer finds the first one's backup.
    private func carriesOn(from base: URL, repo: URL, files: URL) async throws {
        let home = base.appending(path: "home2")
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
        let agent = try start(home: home)
        defer { agent.terminate(); agent.waitUntilExit() }
        let client = SocketClient(home: home)
        _ = try await status(client) { _ in true }
        func setUp(_ password: String, useExisting: Bool) async throws -> AgentStatus {
            try await client.setUp(repo: repo.path, sources: [files.path], password: password, useExisting: useExisting)
        }
        let refusal = await #expect(throws: AgentError.self) { try await setUp("new one", useExisting: false) }
        #expect(refusal?.isExistingBackup == true)
        await #expect(throws: AgentError.self) { try await setUp("wrong", useExisting: true) }
        #expect(try await setUp("test password", useExisting: true).isSetUp)
        // Like the app, ask once the first backup has begun. The old timeline is there before it's done.
        _ = try await status(client) { $0.phase.isWorking || $0.lastBackup != nil }
        let snapshots = try await whenReady(retryAfter: .milliseconds(100)) { try await client.snapshots() }
        #expect(snapshots.count > 1)
        #expect(try await client.history(of: files.appending(path: "note.txt").path).count == 2)
    }

    private func start(home: URL) throws -> Process {
        let agent = Process()
        agent.executableURL = URL(filePath: environment["FERNBACK_AGENT"]!)
        agent.arguments = ["--home", home.path, "--restic", environment["FERNBACK_RESTIC"]!, "agent", "run"]
        agent.standardError = FileHandle.nullDevice
        try agent.run()
        return agent
    }

    /// Waits for a status like this one. The agent may still be starting.
    private func status(_ client: SocketClient, _ isWanted: (AgentStatus) -> Bool) async throws -> AgentStatus {
        while true {
            do {
                for try await status in client.statusUpdates() where isWanted(status) { return status }
            } catch AgentError.notRunning {}
            try await Task.sleep(for: .milliseconds(100))
        }
    }
}
