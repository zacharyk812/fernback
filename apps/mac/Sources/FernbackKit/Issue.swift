import Foundation

/// Something to tell the user about, and what they can do.
public struct Issue: Sendable, Equatable, Identifiable {
    public enum Action: Sendable, Equatable {
        case backUp, testRestore, openFullDiskAccess
    }

    public var title: String
    public var advice: String
    public var details: [String] = []
    public var action: Action?
    /// Problems count against being protected. The rest is good to know.
    public var isProblem: Bool

    public var id: String { title }

    /// Problems have no type in the API, so their wording and the other fields decide the advice.
    public static func all(in status: AgentStatus) -> [Issue] {
        let problems = status.problems.map { problem($0, in: status) }
        return problems + notices(in: status)
    }

    private static func problem(_ text: String, in status: AgentStatus) -> Issue {
        if text.contains("restore test"), !status.proofFailures.isEmpty {
            return Issue(
                title: text,
                advice: "Fernback keeps every old backup until these files pass. Test again, and if they still "
                    + "fail, check the drive for errors with Disk Utility.",
                details: status.proofFailures.map { "\($0.path): \($0.error)" },
                action: .testRestore, isProblem: true
            )
        }
        if text.contains("restore test") {
            return Issue(
                title: text, advice: "Connect your backup drive, then test a restore to check that your backups work.",
                action: .testRestore, isProblem: true
            )
        }
        if text.contains("dated in the future") {
            return Issue(
                title: text, advice: "Correct the date and time in System Settings, then back up again.",
                action: .backUp, isProblem: true
            )
        }
        if text.contains("can't be read"), !status.unreadable.isEmpty {
            let emptied = status.unreadable.filter { $0.contains("replaced by an empty folder") }
            if emptied.count == status.unreadable.count {
                return Issue(
                    title: text,
                    advice: "A folder you back up is now empty. If it’s on another drive, connect that drive, then "
                        + "back up again. Older backups still have its files.",
                    details: status.unreadable, action: .backUp, isProblem: true
                )
            }
            return Issue(
                title: text,
                advice: "macOS may be blocking Fernback. Turn on Full Disk Access, then back up again."
                    + (emptied.isEmpty ? "" : " If a folder on another drive is empty, connect that drive."),
                details: status.unreadable, action: .openFullDiskAccess, isProblem: true
            )
        }
        if !status.isConnected {
            return Issue(
                title: text, advice: "Connect your backup drive. The backup starts by itself.",
                details: errors(in: status), isProblem: true
            )
        }
        return Issue(
            title: text, advice: "Make sure the backup drive works and has free space, then try again.",
            details: errors(in: status), action: .backUp, isProblem: true
        )
    }

    private static func notices(in status: AgentStatus) -> [Issue] {
        var notices: [Issue] = []
        if !status.isConnected, status.problems.isEmpty {
            notices.append(Issue(
                title: "Your backup drive isn’t connected",
                advice: "Connect it when you can. The backup starts by itself.", isProblem: false
            ))
        } else if status.failures > 0, status.problems.isEmpty, let error = status.error {
            notices.append(Issue(
                title: "The last backup didn’t finish",
                advice: "Fernback will try again by itself.", details: [error], action: .backUp, isProblem: false
            ))
        }
        if status.phase == .waitingForPower {
            notices.append(Issue(
                title: "Waiting for more battery",
                advice: "Connect your Mac to power to back up now.", isProblem: false
            ))
        }
        if !status.warnings.isEmpty {
            notices.append(Issue(
                title: "The last backup finished with warnings",
                advice: "You don’t need to do anything unless they keep coming back.",
                details: status.warnings, isProblem: false
            ))
        }
        return notices
    }

    private static func errors(in status: AgentStatus) -> [String] {
        status.error.map { [$0] } ?? []
    }
}
