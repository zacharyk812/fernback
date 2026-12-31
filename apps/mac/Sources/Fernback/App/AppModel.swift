import FernbackKit
import SwiftUI

@Observable
final class AppModel {
    enum Connection: Equatable {
        case connecting
        case offline(message: String)
        case needsNewerApp
        case online(AgentStatus)
    }

    enum Section: Hashable {
        case overview
        case folder(String)
    }

    let mode: LaunchOptions.Mode
    let client: any AgentClient
    let service: AgentService
    let browser: BrowserModel
    let digest: Digest
    let restorer: Restorer
    let notifier: Notifier

    private(set) var connection = Connection.connecting
    /// Moves on every half minute, so "protected" runs out even if the agent has nothing to say.
    private(set) var now = Date.now
    var section = Section.overview
    var failure: String?
    private var offline: Task<Void, Never>?

    init(mode: LaunchOptions.Mode, client given: (any AgentClient)? = nil) {
        self.mode = mode
        client = given ?? Self.client(for: mode)
        service = AgentService(isManaged: mode == .bundled)
        browser = BrowserModel(client: client)
        digest = Digest(client: client)
        restorer = Restorer(client: client)
        notifier = Notifier(isEnabled: !mode.isDemo)
    }

    /// Nil unless the agent is running now and set up, so nothing can show an old status.
    var status: AgentStatus? {
        guard case .online(let status) = connection, status.isSetUp else { return nil }
        return status
    }

    var health: Health? { status.map { Health($0, now: now) } }

    /// Without the drive, the agent remembers to back up once it's connected.
    var canBackUp: Bool { status.map { !$0.phase.isWorking && $0.phase != .waitingForDrive } ?? false }
    var canTest: Bool { status.map { !$0.phase.isWorking && $0.isConnected } ?? false }

    func run() async {
        async let clock: Void = keepTime()
        while !Task.isCancelled {
            var wasOnline = false
            var message = AgentError.notRunning.localizedDescription
            do {
                for try await status in client.statusUpdates() {
                    wasOnline = true
                    receive(status)
                }
            } catch {
                message = error.localizedDescription
            }
            service.refresh()
            if wasOnline {
                // The agent hangs up on slow apps, so try again before saying it's gone.
                goOffline(message, after: .seconds(1))
                try? await Task.sleep(for: .milliseconds(200))
            } else {
                goOffline(message)
                try? await Task.sleep(for: .seconds(2))
            }
        }
        await clock
    }

    private static func client(for mode: LaunchOptions.Mode) -> any AgentClient {
        switch mode {
        case .bundled: SocketClient(home: .applicationSupportDirectory.appending(path: "Fernback"))
        case .development(let home): SocketClient(home: home)
        case .demo(let scenario): DemoClient(scenario)
        }
    }

    private func goOffline(_ message: String, after grace: Duration = .zero) {
        offline?.cancel()
        guard grace > .zero else {
            connection = .offline(message: message)
            return
        }
        offline = Task {
            guard (try? await Task.sleep(for: grace)) != nil else { return }
            connection = .offline(message: message)
        }
    }

    func receive(_ status: AgentStatus) {
        offline?.cancel()
        now = .now
        guard status.apiVersion == 1 else {
            connection = .needsNewerApp
            return
        }
        connection = .online(status)
        guard status.isSetUp else { return }
        notifier.announce(status.problems)
        browser.roots = status.sources
    }

    func backUpNow() { attempt { try await $0.backUpNow() } }

    func testRestore() { attempt { try await $0.testRestore() } }

    func changeSettings(sources: [String], excludes: [String]) {
        attempt { _ = try await $0.changeSettings(sources: sources, excludes: excludes) }
    }

    func open(_ section: Section) {
        self.section = section
        if case .folder(let path) = section { browser.open(path) }
    }

    /// Shows the files as they were, staying in the folder on screen.
    func open(_ snapshot: Snapshot) {
        browser.searchText = ""
        browser.snapshotID = snapshot.id
        guard section == .overview, let folder = browser.folder ?? browser.roots.first else { return }
        section = .folder(browser.root ?? folder)
        browser.open(folder)
    }

    private func attempt(_ action: @escaping (any AgentClient) async throws -> Void) {
        Task {
            do { try await action(client) } catch { failure = error.localizedDescription }
        }
    }

    private func keepTime() async {
        while !Task.isCancelled {
            try? await Task.sleep(for: .seconds(30))
            now = .now
        }
    }
}

extension LaunchOptions.Mode {
    var isDemo: Bool {
        if case .demo = self { true } else { false }
    }
}
