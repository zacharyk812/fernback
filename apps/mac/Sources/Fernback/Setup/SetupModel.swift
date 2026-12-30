import FernbackKit
import Foundation
import Observation

/// The choices made during setup. The password lives only here, until the agent has it.
@Observable
final class SetupModel {
    enum Step: Int, CaseIterable {
        case welcome, destination, folders, password, access
    }

    var step = Step.welcome
    var drives: [Drive] = []
    var destination: URL? {
        didSet { if destination != oldValue { usesExisting = false } }
    }
    var folders: [String]
    var password = ""
    var confirmation = ""
    var knowsPasswordIsFinal = false
    private(set) var isWorking = false
    var failure: String?
    /// Asks whether to carry on with the backup found in the chosen folder.
    var asksAboutExisting = false
    private(set) var usesExisting = false

    private let model: AppModel

    init(model: AppModel) {
        self.model = model
        folders = model.mode.isDemo ? ["/Users/ana"] : [NSHomeDirectory()]
        refreshDrives()
    }

    func refreshDrives() {
        drives = model.mode.isDemo ? Drive.samples : Drive.external()
    }

    /// Backups go in their own folder, so they never mix with other files.
    var repo: URL? { destination?.appending(path: "Fernback") }

    var destinationProblem: String? {
        guard let repo else { return nil }
        if folders.contains(where: { repo.path == $0 || repo.path.hasPrefix($0 + "/") }) {
            return "This is inside a folder you’re backing up. Choose another place."
        }
        return nil
    }

    var destinationWarning: String? {
        guard let destination, destinationProblem == nil, !drives.contains(where: { $0.url == destination }),
              Self.volume(of: destination) == Self.volume(of: URL(filePath: NSHomeDirectory())) else { return nil }
        return "This is on the same drive as your files. If that drive fails, you lose both."
    }

    var passwordProblem: String? {
        if usesExisting { return nil }
        if !confirmation.isEmpty, password != confirmation { return "The passwords don’t match." }
        if !password.isEmpty, password.count < 8 { return "Use at least 8 characters." }
        return nil
    }

    var canContinue: Bool {
        guard !isWorking else { return false }
        return switch step {
        case .welcome: true
        case .destination: repo != nil && destinationProblem == nil
        case .folders: !folders.isEmpty && destinationProblem == nil
        case .password:
            usesExisting ? !password.isEmpty
                : password.count >= 8 && password == confirmation && knowsPasswordIsFinal
        case .access: true
        }
    }

    func addFolders(_ urls: [URL]) {
        for path in urls.map(\.path) where !folders.contains(path) { folders.append(path) }
    }

    func goBack() {
        step = Step(rawValue: step.rawValue - 1) ?? step
    }

    /// An existing backup keeps its own password, so ask for that one.
    func useExisting() {
        usesExisting = true
        password = ""
        confirmation = ""
        step = .password
    }

    func goForward() async {
        guard canContinue else { return }
        isWorking = true
        defer { isWorking = false }
        do {
            if step == .welcome { try await startAgent() }
            if step == .access {
                try await finish()
            } else {
                step = Step(rawValue: step.rawValue + 1) ?? step
            }
        } catch let error as AgentError where error.isExistingBackup {
            asksAboutExisting = true
        } catch {
            failure = error.localizedDescription
        }
    }

    /// Setup needs the agent. It may also know about a backup that's already set up.
    private func startAgent() async throws {
        if case .online = model.connection { return }
        try model.service.start()
        for _ in 0..<50 {
            if case .online = model.connection { return }
            try await Task.sleep(for: .milliseconds(200))
        }
        throw AgentError.notRunning
    }

    private func finish() async throws {
        guard let repo else { return }
        let status = try await model.client.setUp(
            repo: repo.path, sources: folders, password: password, useExisting: usesExisting
        )
        password = ""
        confirmation = ""
        model.receive(status)
        await model.notifier.askPermission()
    }

    private static func volume(of url: URL) -> NSObject? {
        (try? url.resourceValues(forKeys: [.volumeIdentifierKey]))?.volumeIdentifier as? NSObject
    }
}
