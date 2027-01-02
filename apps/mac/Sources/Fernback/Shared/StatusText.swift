import FernbackKit
import Foundation

/// The words for how the backup is doing, shared by the window and the menu bar.
struct StatusText {
    var title: String
    var activity: String?
    var lastBackup: String?

    init(_ model: AppModel) {
        switch model.connection {
        case .connecting: title = "Connecting…"
        case .offline(let message): title = message
        case .needsNewerApp: title = "Fernback needs an update"
        case .online(let status):
            guard status.isSetUp else {
                title = "Backup isn’t set up yet"
                return
            }
            title = Health(status, now: model.now).title
            activity = Self.activity(status, now: model.now)
            lastBackup = status.lastBackup.map { "Last backup \($0.ago(from: model.now))" }
        }
    }

    var menuLines: [String] { [title, lastBackup, activity].compactMap(\.self) }

    private static func activity(_ status: AgentStatus, now: Date) -> String? {
        switch status.phase {
        case .backingUp: status.progress?.percent.map { "Backing up, \($0)…" } ?? "Backing up…"
        case .proving: "Testing a restore…"
        case .cleaningUp: "Removing old backups…"
        case .waitingForDrive: "Waiting for the backup drive"
        case .waitingForPower: "Waiting for more battery"
        case .waitingToRetry: status.nextBackup.map { "Trying again \($0.ahead(from: now))" } ?? "Trying again soon"
        case .idle, .unknown: status.nextBackup.map { "Next backup \($0.ahead(from: now))" }
        }
    }
}
