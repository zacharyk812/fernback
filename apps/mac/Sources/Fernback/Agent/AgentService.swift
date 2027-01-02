import Observation
import ServiceManagement

/// Starts and stops the agent inside this app, using macOS's own list of background items.
@Observable
final class AgentService {
    enum State {
        /// Someone else runs the agent: development, or the demo.
        case unmanaged
        case missing
        case off
        case needsApproval
        case on
    }

    private(set) var state = State.unmanaged
    private let isManaged: Bool

    init(isManaged: Bool) {
        self.isManaged = isManaged
        refresh()
    }

    func refresh() {
        guard isManaged else { return }
        guard Self.isBundled else {
            state = .missing
            return
        }
        // macOS says "not found" until the first time an agent is registered.
        state = switch Self.agent.status {
        case .enabled: .on
        case .requiresApproval: .needsApproval
        default: .off
        }
    }

    func start() throws {
        guard isManaged, state == .off else { return }
        defer { refresh() }
        do {
            try Self.agent.register()
        } catch where Self.agent.status == .requiresApproval {
            // The user turned it off in System Settings. The window explains what to do.
        }
    }

    func restart() async throws {
        guard isManaged else { return }
        try await Self.agent.unregister()
        refresh()
        try start()
    }

    func openLoginItemsSettings() { SMAppService.openSystemSettingsLoginItems() }

    var canOpenAtLogin: Bool { isManaged && Self.isBundled }

    var opensAtLogin: Bool { canOpenAtLogin && SMAppService.mainApp.status == .enabled }

    func setOpensAtLogin(_ isOn: Bool) throws {
        guard canOpenAtLogin else { return }
        if isOn { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
    }

    private static let plist = "io.github.zacharyk812.fernback.plist"
    private static var agent: SMAppService { .agent(plistName: plist) }

    private static var isBundled: Bool {
        let contents = Bundle.main.bundleURL.appending(path: "Contents")
        return ["Library/LaunchAgents/\(plist)", "Helpers/fernback"].allSatisfy {
            FileManager.default.fileExists(atPath: contents.appending(path: $0).path)
        }
    }
}
