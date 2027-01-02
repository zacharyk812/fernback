import FernbackKit
import Foundation
import UserNotifications

/// Tells the user about new problems, once each, even across launches.
final class Notifier {
    private static let key = "knownProblems"
    private let isEnabled: Bool
    private let defaults: UserDefaults
    private let post: @MainActor ([AgentStatus.Problem]) -> Void
    private var tracker: ProblemTracker

    init(
        isEnabled: Bool, defaults: UserDefaults = .standard,
        post: @escaping @MainActor ([AgentStatus.Problem]) -> Void = Notifier.notify
    ) {
        self.isEnabled = isEnabled
        self.defaults = defaults
        self.post = post
        tracker = defaults.data(forKey: Self.key).flatMap { try? JSONDecoder().decode(ProblemTracker.self, from: $0) }
            ?? ProblemTracker()
    }

    func announce(_ problems: [AgentStatus.Problem]) {
        guard isEnabled else { return }
        let before = tracker
        let new = tracker.newProblems(in: problems)
        guard tracker != before else { return }
        defaults.set(try? JSONEncoder().encode(tracker), forKey: Self.key)
        if !new.isEmpty { post(new) }
    }

    func askPermission() async {
        guard isEnabled, Self.isAvailable else { return }
        _ = try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound])
    }

    /// Notifications need a real app, not a bare program or a test.
    private static var isAvailable: Bool { Bundle.main.bundlePath.hasSuffix(".app") }

    static func notify(_ problems: [AgentStatus.Problem]) {
        guard isAvailable else { return }
        let content = UNMutableNotificationContent()
        content.title = "Your Backup Needs Attention"
        content.body = problems.map(\.message).map { $0.hasSuffix(".") ? $0 : $0 + "." }.joined(separator: " ")
        content.sound = .default
        UNUserNotificationCenter.current().add(
            UNNotificationRequest(identifier: UUID().uuidString, content: content, trigger: nil)
        )
    }
}
