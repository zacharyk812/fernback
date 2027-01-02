import Foundation
import Testing
@testable import FernbackKit

private let now = Date(timeIntervalSince1970: 1_798_660_000)

private func status(_ change: (inout AgentStatus) -> Void) -> AgentStatus {
    var status = AgentStatus()
    status.isSetUp = true
    status.isConnected = true
    status.lastBackup = now.addingTimeInterval(-600)
    change(&status)
    return status
}

struct HealthTests {
    @Test func isProtectedOnlyWhenTheContractSaysSo() {
        #expect(Health(status { _ in }, now: now) == .protected)
        #expect(Health(status { $0.lastBackup = now.addingTimeInterval(-86_399) }, now: now) == .protected)
        #expect(Health(status { $0.lastBackup = now.addingTimeInterval(-86_400) }, now: now) == .noRecentBackup)
        #expect(Health(status { $0.lastBackup = now.addingTimeInterval(9_000) }, now: now) == .noRecentBackup)
        #expect(Health(status { $0.lastBackup = nil }, now: now) == .noBackupYet)
        #expect(Health(status { $0.problems = [.init(code: "x", message: "x")] }, now: now) == .needsAttention)
    }
}

struct IssueTests {
    private func problems(_ codes: String...) -> [AgentStatus.Problem] {
        codes.map { .init(code: $0, message: "About \($0)") }
    }

    @Test func aHealthyBackupHasNoIssues() {
        #expect(Issue.all(in: status { _ in }).isEmpty)
    }

    @Test func eachCodeGetsFittingAdvice() {
        let issues = Issue.all(in: status {
            $0.error = "disk full"
            $0.proofFailures = [.init(path: "/a", error: "was not restored")]
            $0.unreadable = ["/b: can't be read"]
            $0.problems = problems(
                "no_recent_backup", "backups_failing", "restore_test_failed", "restore_test_overdue", "unreadable",
                "clock_wrong"
            )
        })
        #expect(issues.map(\.action) == [.backUp, .backUp, .testRestore, .testRestore, .openFullDiskAccess, .backUp])
        #expect(issues.map(\.details) == [
            ["disk full"], ["disk full"], ["/a: was not restored"], [], ["/b: can't be read"], [],
        ])
        #expect(issues.map(\.title).first == "About no_recent_backup")
        #expect(!issues.contains { $0.advice == nil || !$0.isProblem })
    }

    @Test func anUnknownCodeShowsOnlyItsMessage() {
        let issues = Issue.all(in: status { $0.error = "x"; $0.problems = problems("brand_new") })
        #expect(issues == [Issue(id: "brand_new", title: "About brand_new", isProblem: true)])
    }

    @Test func aMissingDriveIsOnlyANoticeAtFirst() {
        let notice = Issue.all(in: status { $0.isConnected = false })
        #expect(notice.map(\.isProblem) == [false])
        let problem = Issue.all(in: status { $0.isConnected = false; $0.problems = problems("no_recent_backup") })
        #expect(problem.count == 1)
        #expect(problem[0].advice?.contains("Connect your backup drive") == true)
    }
}

struct ProblemTrackerTests {
    @Test func reportsEachProblemOnce() {
        func problem(_ code: String, _ message: String) -> AgentStatus.Problem { .init(code: code, message: message) }
        let stale = problem("no_recent_backup", "No backup for 3 days"), other = problem("unreadable", "1 file")
        var tracker = ProblemTracker()
        #expect(tracker.newProblems(in: [stale]) == [stale])
        #expect(tracker.newProblems(in: [problem("no_recent_backup", "No backup for 4 days")]).isEmpty)
        #expect(tracker.newProblems(in: [stale, other]) == [other])
        #expect(tracker.newProblems(in: []).isEmpty)
        #expect(tracker.newProblems(in: [other]) == [other])
    }
}

struct TemporaryFoldersTests {
    @Test func removesOnlyItsOwn() throws {
        let root = URL.temporaryDirectory.appending(path: UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let folders = TemporaryFolders(root: root)
        let folder = try folders.make()
        let mode = try FileManager.default.attributesOfItem(atPath: folder.path)[.posixPermissions] as? Int
        #expect(mode == 0o700)
        folders.remove(root)
        #expect(FileManager.default.fileExists(atPath: folder.path))

        let abandoned = root.appending(path: "999999999")
        try FileManager.default.createDirectory(at: abandoned, withIntermediateDirectories: true)
        folders.removeAbandoned()
        #expect(!FileManager.default.fileExists(atPath: abandoned.path))
        #expect(FileManager.default.fileExists(atPath: folder.path))

        folders.removeAll()
        #expect(!FileManager.default.fileExists(atPath: folder.path))
    }
}

struct MomentTests {
    private func moments(_ days: [Double]) -> [String] {
        let snapshots = days.map { Snapshot(id: "\($0)", time: now.addingTimeInterval(-$0 * 86_400), isFull: true) }
        return Moment.all(in: snapshots, now: now).map { "\($0.name) \($0.id)" }
    }

    @Test func offersBackupsFromFurtherAndFurtherBack() {
        #expect(moments([90, 40, 8, 6, 1.5, 0.5, 0.1]) == [
            "Latest Backup 0.1", "A Day Ago 1.5", "A Week Ago 8.0", "A Month Ago 40.0", "Oldest Backup 90.0",
        ])
    }

    @Test func offersEachBackupOnce() {
        #expect(moments([]).isEmpty)
        #expect(moments([3]) == ["Latest Backup 3.0"])
        #expect(moments([9, 0.1]) == ["Latest Backup 0.1", "Oldest Backup 9.0"])
        #expect(moments([90, 50, 0.1]) == ["Latest Backup 0.1", "A Day Ago 50.0", "Oldest Backup 90.0"])
    }
}

struct DemoClientTests {
    let client = DemoClient(now: now, pace: .milliseconds(10))

    @Test func showsFilesAsTheyWere() async throws {
        let snapshots = try await client.snapshots()
        #expect(snapshots == snapshots.sorted { $0.time < $1.time })
        let latest = try await client.list("/Users/ana/Documents", snapshot: nil)
        #expect(!latest.contains { $0.name == "Sourdough notes.txt" })
        #expect(latest.contains { $0.name == "Thesis" && $0.kind == .folder })
        let old = try #require(snapshots.last { $0.time < now.addingTimeInterval(-61 * 3600) })
        let then = try await client.list("/Users/ana/Documents", snapshot: old.id)
        #expect(then.first { $0.name == "Sourdough notes.txt" }?.isCurrent == false)
    }

    @Test func findsDeletedFiles() async throws {
        let found = try await client.search("sourdough", limit: 10)
        #expect(found.map(\.isCurrent) == [false])
        let versions = try await client.history(of: found[0].path)
        #expect(versions.count == 2)
        #expect(versions[0].modified > versions[1].modified)
    }

    @Test func neverOverwrites() async throws {
        let folder = URL.temporaryDirectory.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let path = "/Users/ana/Documents/Garden plan.txt"
        let first = try await client.restore(path, snapshot: nil, into: folder)
        let second = try await client.restore(path, snapshot: nil, into: folder)
        #expect(first.lastPathComponent == "Garden plan.txt")
        #expect(second.lastPathComponent == "Garden plan 2.txt")
        let thesis = try await client.restore("/Users/ana/Documents/Thesis", snapshot: nil, into: folder)
        #expect(FileManager.default.fileExists(atPath: thesis.appending(path: "Chapter 1.md").path))
    }

    @Test func backsUpWhenAsked() async throws {
        let before = try await client.snapshots().count
        var updates = client.statusUpdates().makeAsyncIterator()
        _ = try await updates.next()
        try await client.backUpNow()
        var amounts: [Int64] = []
        var status = try #require(try await updates.next())
        while status.phase == .backingUp {
            amounts.append(try #require(status.progress).bytes)
            status = try #require(try await updates.next())
        }
        #expect(amounts.count > 1 && amounts == amounts.sorted())
        #expect(status.phase == .proving && status.progress == nil)
        #expect(try await updates.next()?.phase == .idle)
        #expect(try await client.snapshots().count == before + 1)
    }
}
