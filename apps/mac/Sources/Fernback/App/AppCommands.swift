import FernbackKit
import SwiftUI

struct AppCommands: Commands {
    @Bindable var model: AppModel
    @AppStorage(Preference.timelineLayout) private var layout = TimelineLayout.strip
    @AppStorage(Preference.showsDevelopMenu) private var showsDevelopMenu = false

    private var browser: BrowserModel { model.browser }
    private var isBrowsing: Bool { model.status != nil && model.section != .overview }
    private var selection: [Entry] { isBrowsing || browser.isSearching ? browser.selectedVersions : [] }

    var body: some Commands {
        SidebarCommands()
        InspectorCommands()

        CommandGroup(after: .newItem) {
            Button("Quick Look", systemImage: "eye") { model.restorer.preview(selection[0]) }
                .keyboardShortcut("y")
                .disabled(selection.count != 1 || selection[0].kind != .file)
            Button("Restore…", systemImage: "arrow.counterclockwise") { model.restorer.restore(selection) }
                .keyboardShortcut("r")
                .disabled(selection.isEmpty || model.restorer.isRestoring)
            Button("Restore to Original Folder") { model.restorer.restoreToOriginalFolder(selection) }
                .keyboardShortcut("r", modifiers: [.command, .shift])
                .disabled(selection.isEmpty || model.restorer.isRestoring)
        }

        CommandGroup(after: .textEditing) {
            Button("Find in Backups", systemImage: "magnifyingglass") { browser.isSearchFieldActive = true }
                .keyboardShortcut("f")
                .disabled(model.status == nil)
        }

        CommandMenu("Go") {
            Button("Back", systemImage: "chevron.backward") { browser.goBack() }
                .keyboardShortcut("[")
                .disabled(!isBrowsing || !browser.canGoBack)
            Button("Forward", systemImage: "chevron.forward") { browser.goForward() }
                .keyboardShortcut("]")
                .disabled(!isBrowsing || !browser.canGoForward)
            Button("Enclosing Folder", systemImage: "folder") { browser.goUp() }
                .keyboardShortcut(.upArrow)
                .disabled(!isBrowsing || !browser.canGoUp)
            Divider()
            Button("Overview") { model.open(.overview) }
                .keyboardShortcut("1")
                .disabled(model.status == nil)
        }

        CommandMenu("Backup") {
            Button("Back Up Now", systemImage: "arrow.clockwise") { model.backUpNow() }
                .keyboardShortcut("b", modifiers: [.command, .shift])
                .disabled(!model.canBackUp)
            Button("Test a Restore") { model.testRestore() }
                .disabled(!model.canBackUp)
            Divider()
            Button("Earlier Backup") { browser.step(-1) }
                .keyboardShortcut(.leftArrow, modifiers: [.command, .option])
                .disabled(!isBrowsing || !browser.canStep(-1))
            Button("Later Backup") { browser.step(1) }
                .keyboardShortcut(.rightArrow, modifiers: [.command, .option])
                .disabled(!isBrowsing || !browser.canStep(1))
            Button("Latest Backup") { browser.snapshotID = nil }
                .disabled(!isBrowsing || browser.snapshotID == nil)
        }

        if showsDevelopMenu || LaunchOptions.current.isDeveloper {
            CommandMenu("Develop") {
                Picker("Timeline Layout", selection: $layout) {
                    ForEach(TimelineLayout.allCases) { Text($0.title).tag($0) }
                }
                .pickerStyle(.inline)
            }
        }

        CommandGroup(replacing: .help) {
            Link("Fernback Help", destination: Links.help)
        }
    }
}
