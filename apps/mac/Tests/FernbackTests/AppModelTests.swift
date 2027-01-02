import FernbackKit
import Foundation
import Testing
@testable import Fernback

struct AppModelTests {
    @Test func readsLaunchOptions() {
        func mode(_ arguments: [String], _ environment: [String: String] = [:]) -> LaunchOptions.Mode {
            LaunchOptions(arguments: arguments, environment: environment).mode
        }
        #expect(mode([]) == .bundled)
        #expect(mode(["--demo"]) == .demo(.healthy))
        #expect(mode(["--demo=unplugged"], ["FERNBACK_HOME": "/x"]) == .demo(.unplugged))
        #expect(mode([], ["FERNBACK_HOME": "/x"]) == .development(home: URL(filePath: "/x")))
    }

    @Test func hidesOldStatusWhenTheAgentIsGone() async throws {
        let model = AppModel(mode: .demo(.stopped))
        let run = Task { await model.run() }
        defer { run.cancel() }
        try await wait { model.connection != .connecting }
        #expect(model.connection == .offline(message: AgentError.notRunning.localizedDescription))
        #expect(model.status == nil && model.health == nil && !model.canBackUp)
    }

    @Test func rejectsANewerAgent() {
        let model = AppModel(mode: .demo(.healthy))
        var status = AgentStatus()
        status.apiVersion = 2
        status.isSetUp = true
        model.receive(status)
        #expect(model.connection == .needsNewerApp && model.status == nil)
    }

    @Test func notifiesOncePerProblemAcrossLaunches() {
        let suite = "fernback-tests"
        let defaults = UserDefaults(suiteName: suite)!
        defer { defaults.removePersistentDomain(forName: suite) }
        let problem = AgentStatus.Problem(code: "a", message: "A")
        var posts: [[AgentStatus.Problem]] = []
        for _ in 0..<2 {
            let notifier = Notifier(isEnabled: true, defaults: defaults) { posts.append($0) }
            notifier.announce([problem])
            notifier.announce([problem])
        }
        #expect(posts == [[problem]])
    }

    private func wait(until isDone: () -> Bool) async throws {
        for _ in 0..<200 where !isDone() { try await Task.sleep(for: .milliseconds(10)) }
    }
}

/// The demo, with a connection that drops and an agent that isn't ready at first.
private actor FlakyClient: AgentClient {
    private let demo = DemoClient()
    private var connectionsLeft: Int
    private var busyAnswersLeft: Int

    init(connections: Int = 0, busyAnswers: Int = 0) {
        connectionsLeft = connections
        busyAnswersLeft = busyAnswers
    }

    nonisolated func statusUpdates() -> AsyncThrowingStream<AgentStatus, any Error> {
        AsyncThrowingStream { updates in
            Task {
                if await self.connect() {
                    var status = AgentStatus()
                    status.isSetUp = true
                    updates.yield(status)
                }
                updates.finish(throwing: AgentError.notRunning)
            }
        }
    }

    private func connect() -> Bool {
        connectionsLeft -= 1
        return connectionsLeft >= 0
    }

    func snapshots() async throws -> [Snapshot] {
        busyAnswersLeft -= 1
        guard busyAnswersLeft < 0 else { throw AgentError.refused(code: -32001, message: "Not ready.") }
        return try await demo.snapshots()
    }

    func setUp(repo: String, sources: [String], password: String, useExisting: Bool) async throws -> AgentStatus {
        throw AgentError.notRunning
    }
    func changeSettings(sources: [String], excludes: [String]) async throws -> AgentStatus { throw AgentError.notRunning }
    func backUpNow() async throws {}
    func testRestore() async throws {}
    func list(_ path: String, snapshot: String?) async throws -> [Entry] { try await demo.list(path, snapshot: snapshot) }
    func history(of path: String) async throws -> [Entry] { try await demo.history(of: path) }
    func search(_ text: String, limit: Int) async throws -> [Entry] { try await demo.search(text, limit: limit) }
    func recent(in folder: String, limit: Int) async throws -> [Entry] { [] }
    func size(of folder: String) async throws -> FolderSize { FolderSize(files: 0, bytes: 0) }
    func restore(_ path: String, snapshot: String?, into folder: URL) async throws -> URL {
        try await demo.restore(path, snapshot: snapshot, into: folder)
    }
}

struct ConnectionTests {
    @Test func reconnectsQuietlyThenGivesUp() async throws {
        let model = AppModel(mode: .demo(.healthy), client: FlakyClient(connections: 3))
        var states: [AppModel.Connection] = []
        let run = Task { await model.run() }
        defer { run.cancel() }
        for _ in 0..<150 {
            if states.last != model.connection { states.append(model.connection) }
            try await Task.sleep(for: .milliseconds(10))
        }
        #expect(states.count == 3)
        #expect(states.first == .connecting)
        #expect(states.last == .offline(message: AgentError.notRunning.localizedDescription))
    }

    @Test func waitsForTheTimeline() async throws {
        let browser = BrowserModel(client: FlakyClient(busyAnswers: 1))
        let load = Task { await browser.loadSnapshots() }
        for _ in 0..<100 where !browser.isPreparing { try await Task.sleep(for: .milliseconds(5)) }
        #expect(browser.isPreparing && browser.problem == nil)
        await load.value
        #expect(!browser.isPreparing && !browser.snapshots.isEmpty)
    }

    @Test func canBackUpWithoutTheDrive() async throws {
        let model = AppModel(mode: .demo(.healthy))
        var status = AgentStatus()
        status.isSetUp = true
        model.receive(status)
        #expect(model.canBackUp && !model.canTest)
        status.phase = .waitingForDrive
        model.receive(status)
        #expect(!model.canBackUp)
    }
}

struct DateTests {
    @Test func showsTheYearOnlyWhenNeeded() throws {
        let newYear = try Date("2027-01-02T12:00:00Z", strategy: .iso8601)
        #expect(!newYear.addingTimeInterval(-9 * 86_400).briefly(from: newYear).contains("2026"))
        #expect(newYear.addingTimeInterval(-360 * 86_400).briefly(from: newYear).contains("2026"))
    }
}

struct ProgressTests {
    @Test func neverClaimsTooMuch() {
        typealias Progress = AgentStatus.Progress
        #expect(Progress(files: 1, bytes: 90).percent == nil)
        #expect(Progress(files: 1, bytes: 90).summary == "1 file checked so far")
        #expect(Progress(files: 1, bytes: 999, totalBytes: 1000).percent == 99.formatted(.percent))
        #expect(Progress(files: 1, bytes: 1000, totalBytes: 1000).percent == 99.formatted(.percent))
        #expect(Progress(files: 0, bytes: 0, totalBytes: 0).fraction == nil)
    }

    @Test(arguments: [
        (20, "less than a minute left"), (70, "about 1 minute left"), (200, "about 3 minutes left"),
        (1860, "about 30 minutes left"), (5400, "about 90 minutes left"), (5500, "about 2 hours left"),
    ]) func guessesRoughly(seconds: Int, text: String) {
        #expect(AgentStatus.Progress.timeLeft(seconds) == text)
    }
}

struct SetupModelTests {
    private func setup() async throws -> (AppModel, SetupModel, Task<Void, Never>) {
        let model = AppModel(mode: .demo(.new))
        let run = Task { await model.run() }
        for _ in 0..<200 where model.connection == .connecting { try await Task.sleep(for: .milliseconds(10)) }
        return (model, SetupModel(model: model), run)
    }

    @Test func needsAMatchingUnderstoodPassword() async throws {
        let (_, setup, run) = try await setup()
        defer { run.cancel() }
        setup.step = .password
        setup.password = "long enough"
        setup.confirmation = "long enougj"
        setup.knowsPasswordIsFinal = true
        #expect(!setup.canContinue && setup.passwordProblem != nil)
        setup.confirmation = "long enough"
        #expect(setup.canContinue)
        setup.knowsPasswordIsFinal = false
        #expect(!setup.canContinue)
    }

    @Test func refusesToBackUpTheBackup() async throws {
        let (_, setup, run) = try await setup()
        defer { run.cancel() }
        setup.step = .destination
        setup.destination = URL(filePath: "/Users/ana/Backups")
        #expect(setup.destinationProblem != nil && !setup.canContinue)
    }

    @Test func asksBeforeUsingAnExistingBackup() async throws {
        let (model, setup, run) = try await setup()
        defer { run.cancel() }
        setup.destination = URL(filePath: "/Volumes/Travel SSD")
        setup.password = "new password"
        setup.step = .access
        await setup.goForward()
        #expect(setup.asksAboutExisting && setup.failure == nil)

        setup.useExisting()
        #expect(setup.step == .password && setup.password.isEmpty && !setup.canContinue)
        setup.password = "old"
        #expect(setup.canContinue)
        setup.step = .access
        await setup.goForward()
        #expect(model.status?.repo == "/Volumes/Travel SSD/Fernback")
        #expect(setup.password.isEmpty && setup.confirmation.isEmpty)
    }
}

struct RestorerTests {
    /// Each test needs its own folder, since cleaning up removes everything this process made.
    private func restorer(_ client: DemoClient) -> Restorer {
        let root = URL.temporaryDirectory.appending(path: "fernback-tests/\(UUID().uuidString)")
        return Restorer(client: client, temporary: TemporaryFolders(root: root))
    }

    @Test func cleansUpPreviews() async throws {
        let client = DemoClient()
        let restorer = self.restorer(client)
        defer { restorer.temporary.removeAll() }
        let entry = try #require(try await client.history(of: "/Users/ana/Documents/Garden plan.txt").last)
        restorer.preview(entry)
        for _ in 0..<200 where restorer.previewed == nil { try await Task.sleep(for: .milliseconds(10)) }
        let copy = try #require(restorer.previewed)
        #expect(FileManager.default.fileExists(atPath: copy.path))
        restorer.previewed = nil
        #expect(!FileManager.default.fileExists(atPath: copy.deletingLastPathComponent().path))
    }

    @Test func saysWhenTheOriginalFolderIsGone() async throws {
        let client = DemoClient()
        let restorer = self.restorer(client)
        let entry = try #require(try await client.history(of: "/Users/ana/Documents/Garden plan.txt").first)
        await restorer.restore([entry]) { _ in URL(filePath: "/nowhere/at/all") }
        #expect(restorer.failure?.contains("no longer exists") == true)
        #expect(restorer.activity == nil)
    }

    @Test func dragsOutARestoredFile() async throws {
        let client = DemoClient()
        let restorer = self.restorer(client)
        defer { restorer.temporary.removeAll() }
        let entry = try #require(try await client.history(of: "/Users/ana/Documents/Garden plan.txt").first)
        let provider = NSItemProvider()
        provider.register(DraggedEntry(entry: entry, restorer: restorer))
        #expect(provider.registeredTypeIdentifiers == ["public.data"])
        #expect(provider.suggestedName == "Garden plan.txt")
        let size = try await withCheckedThrowingContinuation { (done: CheckedContinuation<Int, any Error>) in
            _ = provider.loadFileRepresentation(forTypeIdentifier: "public.data") { @Sendable url, error in
                done.resume(with: Result { try Data(contentsOf: url ?? { throw error! }()).count })
            }
        }
        #expect(size > 0)
    }
}
