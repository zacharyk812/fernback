import FernbackKit
import QuickLook
import SwiftUI

struct MainView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        Group {
            switch model.connection {
            case .connecting:
                ProgressView("Connecting…").frame(maxWidth: .infinity, maxHeight: .infinity)
            case .online(let status) where status.isSetUp:
                BackupWindow()
            case .online:
                SetupView(model: model)
            case .offline where model.service.state == .off:
                SetupView(model: model)
            case .offline(let message):
                AgentOffView(message: message)
            case .needsNewerApp:
                ContentUnavailableView(
                    "Update Fernback", systemImage: "arrow.down.circle",
                    description: Text("The background agent is newer than this app.")
                )
            }
        }
        .frame(minWidth: 760, minHeight: 520)
        .alert("Something Went Wrong", isPresented: failureIsShown) {
            Button("OK") {}
        } message: {
            Text(model.failure ?? model.restorer.failure ?? "")
        }
    }

    private var failureIsShown: Binding<Bool> {
        Binding { model.failure != nil || model.restorer.failure != nil } set: { isShown in
            guard !isShown else { return }
            model.failure = nil
            model.restorer.failure = nil
        }
    }
}

/// The window once a backup is set up.
private struct BackupWindow: View {
    @Environment(AppModel.self) private var model
    @AppStorage("showsVersions") private var showsVersions = true

    private var showsFiles: Bool { model.browser.isSearching || model.section != .overview }

    var body: some View {
        @Bindable var browser = model.browser
        @Bindable var restorer = model.restorer
        NavigationSplitView {
            Sidebar()
        } detail: {
            detail
                .overlay(alignment: .bottom) { RestoreBar(restorer: restorer) }
                .animation(.default, value: restorer.activity)
                .toolbar { toolbar }
        }
        .inspector(isPresented: Binding { showsFiles && showsVersions } set: { if showsFiles { showsVersions = $0 } }) {
            VersionsInspector().inspectorColumnWidth(min: 220, ideal: 250, max: 340)
        }
        .searchable(text: $browser.searchText, isPresented: $browser.isSearchFieldActive, prompt: "Search All Backups")
        .quickLookPreview($restorer.previewed)
        // An existing backup's timeline can appear before the first backup from this Mac is done.
        .task(id: [model.status?.lastBackup as AnyHashable?, model.status?.phase]) { await browser.loadSnapshots() }
        .task(id: browser.searchText) { await browser.search() }
        .onChange(of: browser.isSearching) { browser.selection = [] }
    }

    @ViewBuilder private var detail: some View {
        if model.browser.isSearching {
            SearchResults()
        } else if model.section == .overview {
            OverviewView()
        } else {
            BrowseView()
        }
    }

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        if showsFiles {
            let selection = model.browser.selectedVersions
            ToolbarItemGroup {
                Button("Quick Look", systemImage: "eye") { model.restorer.preview(selection[0]) }
                    .disabled(selection.count != 1 || selection[0].kind != .file)
                    .help("Quick Look")
                Button("Restore…", systemImage: "arrow.counterclockwise") { model.restorer.restore(selection) }
                    .disabled(selection.isEmpty || model.restorer.isRestoring)
                    .help("Restore the selected files")
            }
            ToolbarSpacer(.fixed)
            ToolbarItem {
                Button("Versions", systemImage: "sidebar.trailing") { showsVersions.toggle() }
                    .help(showsVersions ? "Hide versions" : "Show versions")
            }
        }
    }
}

private struct Sidebar: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        List(selection: selection) {
            Label { Text("Overview") } icon: { Image(nsImage: .frond(size: 16)) }.tag(AppModel.Section.overview)
            Section("Backed Up") {
                ForEach(model.browser.roots, id: \.self) { path in
                    Label(path.lastPathName, systemImage: symbol(for: path))
                        .tag(AppModel.Section.folder(path))
                        .help(path.friendlyPath)
                }
            }
        }
        .navigationSplitViewColumnWidth(min: 170, ideal: 200, max: 300)
    }

    private var selection: Binding<AppModel.Section?> {
        Binding { model.browser.isSearching ? nil : model.section } set: { if let section = $0 { model.open(section) } }
    }

    private func symbol(for path: String) -> String {
        if path == NSHomeDirectory() { return "house" }
        return switch path.lastPathName {
        case "Desktop": "menubar.dock.rectangle"
        case "Documents": "doc"
        case "Downloads": "arrow.down.circle"
        case "Pictures": "photo"
        case "Music": "music.note"
        case "Movies": "film"
        default: "folder"
        }
    }
}
