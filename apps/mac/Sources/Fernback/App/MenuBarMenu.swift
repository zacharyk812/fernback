import FernbackKit
import SwiftUI

struct MenuBarMenu: View {
    @Environment(AppModel.self) private var model
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        ForEach(StatusText(model).menuLines, id: \.self) { Text($0) }
        Divider()
        Button("Back Up Now", systemImage: "arrow.clockwise") { model.backUpNow() }
            .disabled(!model.canBackUp)
        Button("Open Fernback", systemImage: "macwindow") {
            openWindow(id: WindowID.main)
            NSApp.activate()
        }
        Divider()
        SettingsLink { Label("Settings…", systemImage: "gear") }
        Button("Quit Fernback") { NSApp.terminate(nil) }
    }
}

struct MenuBarIcon: View {
    let model: AppModel

    var body: some View {
        Image(systemName: symbol)
            .accessibilityLabel("Fernback: \(StatusText(model).title)")
    }

    private var symbol: String {
        guard let status = model.status, let health = model.health else {
            return model.connection == .connecting ? "leaf" : "exclamationmark.triangle"
        }
        if health == .needsAttention { return "exclamationmark.triangle" }
        if status.phase.isWorking { return "leaf.arrow.triangle.circlepath" }
        return health == .protected ? "leaf.fill" : "leaf"
    }
}
