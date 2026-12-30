import AppKit

final class AppDelegate: NSObject, NSApplicationDelegate {
    let model = AppModel(mode: LaunchOptions.current.mode)

    func applicationDidFinishLaunching(_ notification: Notification) {
        Task { await model.run() }
        model.restorer.temporary.removeAbandoned()
        if wasOpenedAtLogin { NSApp.windows.filter(\.canBecomeMain).forEach { $0.close() } }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }

    func applicationWillTerminate(_ notification: Notification) {
        model.restorer.temporary.removeAll()
    }

    func applicationDockMenu(_ sender: NSApplication) -> NSMenu? {
        let menu = NSMenu()
        menu.autoenablesItems = false
        let item = menu.addItem(withTitle: "Back Up Now", action: #selector(backUpNow), keyEquivalent: "")
        item.target = self
        item.isEnabled = model.canBackUp
        return menu
    }

    @objc private func backUpNow() { model.backUpNow() }

    /// Someone logging in wants their desktop, not a backup window.
    private var wasOpenedAtLogin: Bool {
        let event = NSAppleEventManager.shared().currentAppleEvent
        return event?.eventID == kAEOpenApplication
            && event?.paramDescriptor(forKeyword: keyAEPropData)?.enumCodeValue == keyAELaunchedAsLogInItem
    }
}
