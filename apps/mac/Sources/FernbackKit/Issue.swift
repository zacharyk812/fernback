import Foundation

/// Something to tell the user about, and what they can do.
public struct Issue: Sendable, Equatable, Identifiable {
    public enum Action: Sendable, Equatable {
        case backUp, testRestore, openFullDiskAccess
    }

    public var id: String
    public var title: String
    public var advice: String?
    public var details: [String] = []
    public var action: Action?
    /// Problems count against being protected. The rest is good to know.
    public var isProblem: Bool

    public static func all(in status: AgentStatus) -> [Issue] {
        let problems = status.problems.map { problem($0, in: status) }
        return problems + notices(in: status)
    }

    private static func problem(_ problem: AgentStatus.Problem, in status: AgentStatus) -> Issue {
        var issue = Issue(id: problem.code, title: problem.message, isProblem: true)
        switch problem.code {
        case "no_recent_backup", "backups_failing":
            issue.details = status.error.map { [$0] } ?? []
            if status.isConnected {
                issue.advice = "Make sure the backup drive works and has free space, then try again."
                issue.action = .backUp
            } else {
                issue.advice = "Connect your backup drive. The backup starts by itself."
            }
        case "restore_test_failed":
            issue.advice = "Fernback keeps every old backup until these files pass. Test again, and if they still "
                + "fail, check the drive for errors with Disk Utility."
            issue.details = status.proofFailures.map { "\($0.path): \($0.error)" }
            issue.action = .testRestore
        case "restore_test_overdue":
            issue.advice = "Connect your backup drive, then test a restore to check that your backups work."
            issue.action = .testRestore
        case "unreadable":
            issue.advice = "macOS may be blocking Fernback, so turn on Full Disk Access. If a folder is on another "
                + "drive, connect that drive. Then back up again."
            issue.details = status.unreadable
            issue.action = .openFullDiskAccess
        case "clock_wrong":
            issue.advice = "Correct the date and time in System Settings, then back up again."
            issue.action = .backUp
        default: break
        }
        return issue
    }

    private static func notices(in status: AgentStatus) -> [Issue] {
        var notices: [Issue] = []
        if !status.isConnected, status.problems.isEmpty {
            notices.append(Issue(
                id: "not_connected", title: "Your backup drive isn’t connected",
                advice: "Connect it when you can. The backup starts by itself.", isProblem: false
            ))
        } else if status.failures > 0, status.problems.isEmpty, let error = status.error {
            notices.append(Issue(
                id: "failed_once", title: "The last backup didn’t finish",
                advice: "Fernback will try again by itself.", details: [error], action: .backUp, isProblem: false
            ))
        }
        if status.phase == .waitingForPower {
            notices.append(Issue(
                id: "low_battery", title: "Waiting for more battery",
                advice: "Connect your Mac to power to back up now.", isProblem: false
            ))
        }
        if !status.warnings.isEmpty {
            notices.append(Issue(
                id: "warnings", title: "The last backup finished with warnings",
                advice: "You don’t need to do anything unless they keep coming back.",
                details: status.warnings, isProblem: false
            ))
        }
        return notices
    }
}
