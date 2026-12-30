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
    let restorer: Restorer
    let notifier: Notifier

    private(set) var connection = Connection.connecting
    /// Moves on every half minute, so "protected" runs out even if the agent has nothing to say.
    private(set) var now = Date.now
    var section = Section.overview
    var failure: String?

    init(mode: LaunchOptions.Mode) {
        self.mode = mode
        client = switch mode {
        case .bundled:
            SocketClient(home: .applicationSupportDirectory.appending(path: "Fernback"))
        case .development(let home): SocketClient(home: home)
        case .demo(let scenario): DemoClient(scenario)
        }
        service = AgentService(isManaged: mode == .bundled)
        browser = BrowserModel(client: client)
        restorer = Restorer(client: client)
        notifier = Notifier(isEnabled: !mode.isDemo)
    }

    /// Nil unless the agent is running now and set up, so nothing can show an old status.
    var status: AgentStatus? {
        guard case .online(let status) = connection, status.isSetUp else { return nil }
        return status
    }

    var health: Health? { status.map { Health($0, now: now) } }

    var canBackUp: Bool { status.map { !$0.phase.isWorking && $0.isConnected } ?? false }

    func run() async {
        async let clock: Void = keepTime()
        while !Task.isCancelled {
            do {
                for try await status in client.statusUpdates() { receive(status) }
                connection = .offline(message: AgentError.notRunning.localizedDescription)
            } catch {
                connection = .offline(message: error.localizedDescription)
            }
            service.refresh()
            try? await Task.sleep(for: .seconds(2))
        }
        await clock
    }

    func receive(_ status: AgentStatus) {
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
