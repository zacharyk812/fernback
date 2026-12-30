import SwiftUI

/// The agent isn't running. Shows nothing about the backup, since it could be out of date.
struct AgentOffView: View {
    let message: String
    @Environment(AppModel.self) private var model

    var body: some View {
        ContentUnavailableView {
            Label { Text("Backups Aren’t Running") } icon: { Frond().frame(height: 64) }
        } description: {
            Text(advice)
        } actions: {
            switch model.service.state {
            case .needsApproval:
                Button("Open Login Items Settings") { model.service.openLoginItemsSettings() }
                    .buttonStyle(.borderedProminent)
            case .on:
                Button("Restart Background Agent") {
                    Task {
                        do { try await model.service.restart() } catch { model.failure = error.localizedDescription }
                    }
                }
                .buttonStyle(.borderedProminent)
            case .unmanaged, .missing, .off:
                EmptyView()
            }
        }
        .navigationTitle("Overview")
    }

    private var advice: String {
        switch model.service.state {
        case .needsApproval:
            "Fernback was turned off in Login Items. Turn it on under Allow in the Background to keep backing up."
        case .missing: "This copy of Fernback is missing its background agent. Download it again."
        case .on, .off: "\(message) Your existing backups are safe."
        case .unmanaged:
            if case .development(let home) = model.mode {
                "\(message) Start one for \(home.path.friendlyPath) with “fernback agent run”."
            } else {
                message
            }
        }
    }
}
