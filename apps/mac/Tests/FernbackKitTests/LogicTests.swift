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
        #expect(Health(status { $0.problems = ["x"] }, now: now) == .needsAttention)
    }
}

struct IssueTests {
    @Test func aHealthyBackupHasNoIssues() {
        #expect(Issue.all(in: status { _ in }).isEmpty)
    }

    @Test func eachProblemGetsFittingAdvice() {
        let issues = Issue.all(in: status {
            $0.proofFailures = [.init(path: "/a", error: "was not restored")]
            $0.unreadable = ["/b: can't be read"]
            $0.problems = [
                "1 files failed their restore test",
                "1 files or folders can't be read, so they aren't backed up",
                "Something new",
            ]
        })
        #expect(issues.map(\.action) == [.testRestore, .openFullDiskAccess, .backUp])
        #expect(issues.map(\.details) == [["/a: was not restored"], ["/b: can't be read"], []])
        #expect(issues.map(\.isProblem) == [true, true, true])
    }

    @Test func explainsAFolderWhoseDriveIsGone() {
        let empty = "/Volumes/Work: it was replaced by an empty folder. Is its drive connected?"
        let text = "1 files or folders can't be read, so they aren't backed up"
        let only = Issue.all(in: status { $0.unreadable = [empty]; $0.problems = [text] })
        #expect(only[0].action == .backUp && only[0].advice.contains("connect that drive"))
        let mixed = Issue.all(in: status { $0.unreadable = [empty, "/b: can't be read"]; $0.problems = [text] })
        #expect(mixed[0].action == .openFullDiskAccess && mixed[0].advice.contains("connect that drive"))
    }

    @Test func advisesOnOverdueTestsAndWrongClocks() {
        let issues = Issue.all(in: status {
            $0.problems = [
                "No restore test has finished for 4 days",
                "The last backup is dated in the future. Check this computer's clock",
            ]
        })
        #expect(issues.map(\.action) == [.testRestore, .backUp])
        #expect(issues[1].advice.contains("date and time"))
    }

    @Test func aMissingDriveIsOnlyANoticeAtFirst() {
        let notice = Issue.all(in: status { $0.isConnected = false })
        #expect(notice.map(\.isProblem) == [false])
        let problem = Issue.all(in: status { $0.isConnected = false; $0.problems = ["No backup for 3 days"] })
        #expect(problem.map(\.title) == ["No backup for 3 days"])
        #expect(problem[0].advice.contains("Connect your backup drive"))
    }
}

struct ProblemTrackerTests {
    @Test func reportsEachProblemOnce() {
        var tracker = ProblemTracker()
        #expect(tracker.newProblems(in: ["No backup for 3 days"]) == ["No backup for 3 days"])
        #expect(tracker.newProblems(in: ["No backup for 4 days"]).isEmpty)
        #expect(tracker.newProblems(in: ["No backup for 4 days", "Other"]) == ["Other"])
        #expect(tracker.newProblems(in: []).isEmpty)
        #expect(tracker.newProblems(in: ["Other"]) == ["Other"])
    }
}

struct TimelineTests {
    @Test func groupsByDayNewestFirst() {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .gmt
        let times = [-30.0, -26, -2, -1].map { now.addingTimeInterval($0 * 3600) }
        let snapshots = times.enumerated().map { Snapshot(id: "\($0)", time: $1, isFull: true) }
        let days = BackupDay.group(snapshots, calendar: calendar)
        #expect(days.map { $0.snapshots.map(\.id) } == [["3", "2"], ["1", "0"]])
        #expect(days[0].title(now: now, calendar: calendar) == "Today")
        #expect(days[1].title(now: now, calendar: calendar) == "Yesterday")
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
        #expect(try await updates.next()?.phase == .backingUp)
        #expect(try await updates.next()?.phase == .proving)
        #expect(try await updates.next()?.phase == .idle)
        #expect(try await client.snapshots().count == before + 1)
    }
}
