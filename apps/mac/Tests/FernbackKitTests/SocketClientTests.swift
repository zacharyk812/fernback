import Foundation
import Synchronization
import Testing
@testable import FernbackKit

private let statusJSON = """
    {"apiVersion":1,"isSetUp":true,"phase":"idle","repo":"/Volumes/Backup/Fernback","isConnected":true,\
    "driveFree":812000000000,"driveTotal":2000000000000,"sources":["/Users/ana"],"excludes":["node_modules"],\
    "lastBackup":1798660000,"nextBackup":null,"lastAttempt":1798660000,"failures":0,"error":null,\
    "lastProof":1798660000,"provenFiles":50,"proofFailures":[{"path":"/Users/ana/x","error":"was not restored"}],\
    "unreadable":[],"warnings":[],"lastCleanup":null,"problems":[{"code":"no_recent_backup","message":"No backup for 3 days"}],"future":{"a":1}}
    """

private func result(_ json: String) -> [String] { [#"{"jsonrpc":"2.0","id":1,"result":\#(json)}"#] }

@Suite(.timeLimit(.minutes(1)))
struct SocketClientTests {
    @Test func followsStatusUntilTheAgentStops() async throws {
        let server = try FakeServer { method, _, _ in
            #expect(method == "subscribe")
            let busy = statusJSON.replacing("\"idle\"", with: """
                "backing_up","progress":{"files":12,"bytes":250,"totalFiles":90,"totalBytes":1000,"secondsLeft":null}
                """)
            return result(statusJSON) + [#"{"jsonrpc":"2.0","method":"status","params":\#(busy)}"#]
        }
        defer { server.stop() }
        var updates = SocketClient(home: server.home).statusUpdates().makeAsyncIterator()
        let first = try #require(try await updates.next())
        #expect(first.phase == .idle)
        #expect(first.lastBackup == Date(timeIntervalSince1970: 1_798_660_000))
        #expect(first.nextBackup == nil)
        #expect(first.problems == [.init(code: "no_recent_backup", message: "No backup for 3 days")])
        #expect(first.proofFailures == [.init(path: "/Users/ana/x", error: "was not restored")])
        #expect(first.progress == nil)
        let next = try #require(try await updates.next())
        #expect(next.phase == .backingUp)
        #expect(next.progress == .init(files: 12, bytes: 250, totalBytes: 1000))
    }

    @Test func reportsWhenTheAgentGoesAway() async throws {
        let calls = Mutex(0)
        let server = try FakeServer { _, _, _ in calls.withLock { $0 += 1 }; return nil }
        defer { server.stop() }
        await #expect(throws: AgentError.notRunning) {
            for try await _ in SocketClient(home: server.home).statusUpdates() {}
        }
        #expect(calls.withLock { $0 } == 1)
    }

    @Test func reportsAMissingSocket() async {
        let client = SocketClient(home: URL(filePath: "/tmp/fernback-nothing-here"))
        await #expect(throws: AgentError.notRunning) { try await client.snapshots() }
        await #expect(throws: AgentError.notRunning) { for try await _ in client.statusUpdates() {} }
    }

    @Test func givesUpOnASilentAgent() async throws {
        let server = try FakeServer { _, _, _ in [] }
        defer { server.stop() }
        let client = SocketClient(home: server.home, patience: .milliseconds(100))
        await #expect(throws: AgentError.notResponding) { try await client.snapshots() }
        await #expect(throws: AgentError.notResponding) { for try await _ in client.statusUpdates() {} }
    }

    @Test func canBeCancelled() async throws {
        let server = try FakeServer { _, _, _ in [] }
        defer { server.stop() }
        let restore = Task { try await SocketClient(home: server.home).restore("/x", snapshot: nil, into: URL(filePath: "/tmp")) }
        try await Task.sleep(for: .milliseconds(100))
        restore.cancel()
        await #expect(throws: CancellationError.self) { try await restore.value }
    }

    @Test func sendsWhatTheContractAsksFor() async throws {
        let lines = Mutex<[String]>([])
        let server = try FakeServer { method, _, line in
            lines.withLock { $0.append(line) }
            return switch method {
            case "setup", "settings": result(statusJSON)
            case "backup", "test": result("{}")
            case "restore": result(#"{"path":"/tmp/out/a 2.txt"}"#)
            case "size": result(#"{"files":3,"bytes":4096}"#)
            default: result("[]")
            }
        }
        defer { server.stop() }
        let client = SocketClient(home: server.home)
        _ = try await client.setUp(repo: "/Volumes/B/Fernback", sources: ["/Users/ana"], password: "pässword\n\"1\"", useExisting: true)
        _ = try await client.changeSettings(sources: ["/a"], excludes: ["b"])
        try await client.backUpNow()
        try await client.testRestore()
        _ = try await client.snapshots()
        _ = try await client.list("/a", snapshot: nil)
        _ = try await client.history(of: "/a/b")
        _ = try await client.search("b", limit: 5)
        let restored = try await client.restore("/a/b", snapshot: "7f", into: URL(filePath: "/tmp/out"))
        #expect(restored.path == "/tmp/out/a 2.txt")
        _ = try await client.recent(in: "/a", limit: 7)
        #expect(try await client.size(of: "/a") == FolderSize(files: 3, bytes: 4096))

        let sent = try lines.withLock { $0 }.map { line in
            let object = try #require(try JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any])
            #expect(object["jsonrpc"] as? String == "2.0")
            #expect(object["id"] != nil)
            return (object["method"] as? String, object["params"] as? NSDictionary)
        }
        #expect(sent.map(\.0) == ["setup", "settings", "backup", "test", "snapshots", "list", "history", "search", "restore", "recent", "size"])
        #expect(sent[0].1 == ["repo": "/Volumes/B/Fernback", "sources": ["/Users/ana"], "password": "pässword\n\"1\"", "useExisting": true])
        #expect(sent[1].1 == ["sources": ["/a"], "excludes": ["b"]])
        #expect(sent[2].1 == nil)
        #expect(sent[5].1 == ["path": "/a", "snapshot": NSNull()])
        #expect(sent[6].1 == ["path": "/a/b"])
        #expect(sent[7].1 == ["text": "b", "limit": 5])
        #expect(sent[8].1 == ["path": "/a/b", "snapshot": "7f", "target": "/tmp/out"])
        #expect(sent[9].1 == ["path": "/a", "limit": 7])
        #expect(sent[10].1 == ["path": "/a"])
    }

    @Test func readsEntries() async throws {
        let server = try FakeServer { _, _, _ in
            result("""
                [{"path":"/Users/ana/Budget.numbers","name":"Budget.numbers","kind":"file","size":49152,\
                "modified":1798650000,"first":{"id":"a","time":1798650400},"last":{"id":"b","time":1798660000},\
                "snapshot":"b","isCurrent":true},\
                {"path":"/p","name":"p","kind":"socket","size":0,"modified":1,"first":{"id":"a","time":1},\
                "last":{"id":"b","time":2},"snapshot":"b","isCurrent":false}]
                """)
        }
        defer { server.stop() }
        let entries = try await SocketClient(home: server.home).list("/Users/ana", snapshot: nil)
        #expect(entries.map(\.kind) == [.file, .other])
        #expect(entries[0].last.time == Date(timeIntervalSince1970: 1_798_660_000))
        #expect(entries[0].folder == "/Users/ana")
    }

    @Test func passesOnTheAgentsOwnWords() async throws {
        let server = try FakeServer { _, _, _ in
            [#"{"jsonrpc":"2.0","id":1,"error":{"code":-32001,"message":"Busy. Try again soon."}}"#]
        }
        defer { server.stop() }
        await #expect(throws: AgentError.refused(code: -32001, message: "Busy. Try again soon.")) {
            try await SocketClient(home: server.home).backUpNow()
        }
    }

    @Test func asksAgainWhileTheAgentIsBusy() async throws {
        let calls = Mutex(0)
        let server = try FakeServer { _, _, _ in
            calls.withLock { $0 += 1; return $0 } < 3
                ? [#"{"jsonrpc":"2.0","id":1,"error":{"code":-32001,"message":"Not ready."}}"#] : result("[]")
        }
        defer { server.stop() }
        let client = SocketClient(home: server.home)
        var waits = 0
        let snapshots = try await whenReady(retryAfter: .milliseconds(5)) { waits += 1 } _: { try await client.snapshots() }
        #expect(snapshots.isEmpty && waits == 2)
    }

    @Test func rejectsNonsense() async throws {
        let server = try FakeServer { _, _, _ in ["what?"] }
        defer { server.stop() }
        await #expect(throws: AgentError.badReply) { try await SocketClient(home: server.home).snapshots() }
    }

    @Test func readsAStatusBeforeSetup() throws {
        let json = Data(#"{"apiVersion":1,"isSetUp":false,"phase":"idle","repo":null}"#.utf8)
        #expect(try Wire.decode(AgentStatus.self, from: json).isSetUp == false)
    }
}
