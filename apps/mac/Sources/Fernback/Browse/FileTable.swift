import FernbackKit
import SwiftUI

/// Files in columns, like Finder. Used for folders and for search results.
struct FileTable: View {
    let entries: [Entry]
    var showsFolders = false
    @Environment(AppModel.self) private var model
    @AppStorage("showsVersions") private var showsVersions = true

    var body: some View {
        @Bindable var browser = model.browser
        Table(of: Entry.self, selection: $browser.selection, sortOrder: $browser.sortOrder) {
            TableColumn("Name", sortUsing: KeyPathComparator(\Entry.name, comparator: .localizedStandard)) { entry in
                NameCell(entry: entry)
            }
            .width(min: 180, ideal: 190)
            TableColumn("Date Modified", value: \.modified) { entry in
                Text(entry.modified.finderStyle).foregroundStyle(.secondary)
            }
            .width(min: 180, ideal: 188)
            TableColumn("Size", value: \.size) { entry in
                Text(entry.sizeText).foregroundStyle(.secondary).monospacedDigit()
            }
            .width(min: 56, ideal: 62)
            .alignment(.trailing)
            TableColumn(showsFolders ? "Folder" : "Kind", sortUsing: KeyPathComparator(\Entry.folder)) { entry in
                Text(showsFolders ? entry.folder.friendlyPath : entry.kindName)
                    .foregroundStyle(.secondary)
                    .truncationMode(showsFolders ? .head : .tail)
            }
            .width(min: 90, ideal: showsFolders ? 125 : 95)
        } rows: {
            ForEach(entries) { entry in
                if entry.kind == .file {
                    TableRow(entry).draggable(DraggedEntry(entry: entry, restorer: model.restorer))
                } else {
                    TableRow(entry)
                }
            }
        }
        .contextMenu(forSelectionType: String.self) { ids in
            FileActions(entries: entries.filter { ids.contains($0.id) }, showsFolders: showsFolders) {
                browser.selection = ids
                showsVersions = true
            }
        } primaryAction: { ids in
            guard let entry = entries.first(where: { ids.contains($0.id) }), ids.count == 1 else { return }
            if entry.kind == .folder { model.open(entry) } else { model.restorer.preview(entry) }
        }
        .onKeyPress(.space) {
            guard let entry = browser.selectedVersions.first, entry.kind == .file else { return .ignored }
            model.restorer.preview(entry)
            return .handled
        }
    }
}

extension AppModel {
    /// Opens a folder, or the folder a file is in.
    func open(_ entry: Entry) {
        let folder = entry.kind == .folder ? entry.path : entry.folder
        let root = browser.roots.first { folder == $0 || folder.hasPrefix($0 + "/") }
        // A deleted file is only there in an older backup.
        if entry.kind != .folder, !entry.isCurrent { browser.snapshotID = entry.last.id }
        browser.open(folder, selecting: entry.kind == .folder ? nil : entry.path)
        section = .folder(root ?? folder)
    }
}

private struct NameCell: View {
    let entry: Entry

    var body: some View {
        HStack(spacing: 6) {
            Image(nsImage: entry.icon)
                .resizable()
                .frame(width: 16, height: 16)
                .accessibilityHidden(true)
            Text(entry.name)
            if !entry.isCurrent {
                Image(systemName: "clock.arrow.circlepath")
                    .imageScale(.small)
                    .foregroundStyle(.secondary)
                    .help("Changed or deleted since")
                    .accessibilityLabel("Changed or deleted since")
            }
        }
    }
}

/// The menu for files in the table.
private struct FileActions: View {
    let entries: [Entry]
    let showsFolders: Bool
    let showVersions: () -> Void
    @Environment(AppModel.self) private var model

    var body: some View {
        if let entry = entries.first {
            if entries.count == 1 {
                if entry.kind == .folder {
                    Button("Open", systemImage: "folder") { model.open(entry) }
                } else {
                    Button("Quick Look", systemImage: "eye") { model.restorer.preview(entry) }
                        .disabled(entry.kind != .file)
                    Button("Show Versions", systemImage: "clock.arrow.circlepath", action: showVersions)
                }
                if showsFolders {
                    Button("Show in Enclosing Folder", systemImage: "folder") { model.open(entry) }
                }
                Divider()
            }
            Button("Restore…", systemImage: "arrow.counterclockwise") { model.restorer.restore(entries) }
                .disabled(model.restorer.isRestoring)
            Button("Restore to Original Folder") { model.restorer.restoreToOriginalFolder(entries) }
                .disabled(model.restorer.isRestoring)
        }
    }
}
