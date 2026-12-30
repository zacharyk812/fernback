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
        icon.accessibilityLabel("Fernback: \(StatusText(model).title)")
    }

    @ViewBuilder private var icon: some View {
        if model.health == .needsAttention || (model.status == nil && model.connection != .connecting) {
            Image(systemName: "exclamationmark.triangle")
        } else if model.status?.phase.isWorking == true {
            Image(systemName: "arrow.triangle.2.circlepath")
        } else {
            Image(nsImage: .frond(size: 18))
        }
    }
}
