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
        var posts: [[String]] = []
        for _ in 0..<2 {
            let notifier = Notifier(isEnabled: true, defaults: defaults) { posts.append($0) }
            notifier.announce(["A"])
            notifier.announce(["A"])
        }
        #expect(posts == [["A"]])
    }

    private func wait(until isDone: () -> Bool) async throws {
        for _ in 0..<200 where !isDone() { try await Task.sleep(for: .milliseconds(10)) }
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
