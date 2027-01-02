import FernbackKit
import SwiftUI

enum SettingsTab: String {
    case general, folders, skipped
}

struct SettingsView: View {
    @AppStorage(Preference.settingsTab) private var tab = SettingsTab.general

    var body: some View {
        TabView(selection: $tab) {
            Tab("General", systemImage: "gearshape", value: .general) { GeneralSettings() }
            Tab("Folders", systemImage: "folder", value: .folders) { FolderSettings() }
            Tab("Skipped Items", systemImage: "eye.slash", value: .skipped) { SkippedSettings() }
        }
        .frame(width: 480)
        .fixedSize(horizontal: false, vertical: true)
    }
}

struct GeneralSettings: View {
    @Environment(AppModel.self) private var model
    @Environment(\.openURL) private var openURL
    @AppStorage(Preference.showsMenuBarItem) private var showsMenuBarItem = true
    @State private var opensAtLogin = false

    var body: some View {
        Form {
            Section {
                Toggle(isOn: Binding { opensAtLogin } set: { setOpensAtLogin($0) }) {
                    Text("Open Fernback at login")
                    Text(model.service.canOpenAtLogin
                        ? "Backups run in the background either way."
                        : "Not available in the demo or during development.")
                }
                .disabled(!model.service.canOpenAtLogin)
                Toggle("Show in menu bar", isOn: $showsMenuBarItem)
            }
            Section {
                LabeledContent {
                    Button("Open Settings…") { openURL(Links.notifications) }
                } label: {
                    Text("Notifications")
                    Text("Fernback only notifies you about new problems.")
                }
                LabeledContent {
                    Button("Open Settings…") { openURL(Links.fullDiskAccess) }
                } label: {
                    Text("Full Disk Access")
                    Text("Lets Fernback back up Mail, Messages, and other protected folders.")
                }
            }
        }
        .formStyle(.grouped)
        .onAppear { opensAtLogin = model.service.opensAtLogin }
    }

    private func setOpensAtLogin(_ isOn: Bool) {
        do { try model.service.setOpensAtLogin(isOn) } catch { model.failure = error.localizedDescription }
        opensAtLogin = model.service.opensAtLogin
    }
}

struct FolderSettings: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        Form {
            if let status = model.status {
                FolderList(folders: status.sources) { urls in
                    let new = urls.map(\.path).filter { !status.sources.contains($0) }
                    if !new.isEmpty { save(status.sources + new, status) }
                } remove: { path in
                    save(status.sources.filter { $0 != path }, status)
                }
                Section {} footer: {
                    Text("If you remove a folder, new backups leave it out. Older backups still have it.")
                }
            } else {
                Unavailable()
            }
        }
        .formStyle(.grouped)
    }

    private func save(_ sources: [String], _ status: AgentStatus) {
        model.changeSettings(sources: sources, excludes: status.excludes)
    }
}

struct SkippedSettings: View {
    @Environment(AppModel.self) private var model
    @State private var name = ""

    var body: some View {
        Form {
            if let status = model.status {
                Section {
                    ForEach(status.excludes, id: \.self) { item in
                        HStack {
                            Text(item)
                            Spacer()
                            Button("Remove \(item)", systemImage: "minus.circle") {
                                save(status.excludes.filter { $0 != item }, status)
                            }
                            .labelStyle(.iconOnly)
                            .buttonStyle(.borderless)
                        }
                    }
                    HStack {
                        TextField("Name", text: $name, prompt: Text("Name of a file or folder"))
                            .labelsHidden()
                            .onSubmit { add(to: status) }
                        Button("Add") { add(to: status) }.disabled(trimmed.isEmpty)
                    }
                } footer: {
                    Text("Files and folders with exactly these names aren’t backed up. You can also use part of a path, such as Library/Caches.")
                }
            } else {
                Unavailable()
            }
        }
        .formStyle(.grouped)
    }

    private var trimmed: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func add(to status: AgentStatus) {
        guard !trimmed.isEmpty else { return }
        if !status.excludes.contains(trimmed) { save(status.excludes + [trimmed], status) }
        name = ""
    }

    private func save(_ excludes: [String], _ status: AgentStatus) {
        model.changeSettings(sources: status.sources, excludes: excludes)
    }
}

private struct Unavailable: View {
    var body: some View {
        Text("These settings appear when Fernback is set up and its background agent is running.")
            .foregroundStyle(.secondary)
    }
}
