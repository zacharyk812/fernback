import SwiftUI

struct FernbackApp: App {
    @NSApplicationDelegateAdaptor private var delegate: AppDelegate
    @AppStorage(Preference.showsMenuBarItem) private var showsMenuBarItem = true

    private var model: AppModel { delegate.model }

    var body: some Scene {
        Window("Fernback", id: WindowID.main) {
            MainView()
                .environment(model)
        }
        .defaultSize(width: 1080, height: 680)
        .commands { AppCommands(model: model) }

        Settings {
            SettingsView()
                .environment(model)
        }

        MenuBarExtra(isInserted: $showsMenuBarItem) {
            MenuBarMenu()
                .environment(model)
        } label: {
            MenuBarIcon(model: model)
        }
    }
}

enum WindowID {
    static let main = "main"
}

enum Preference {
    static let showsMenuBarItem = "showsMenuBarItem"
    static let timelineLayout = "timelineLayout"
    static let showsDevelopMenu = "showsDevelopMenu"
}
