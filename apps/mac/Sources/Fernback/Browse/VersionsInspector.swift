import FernbackKit
import SwiftUI

/// Every version of the selected file.
struct VersionsInspector: View {
    @Environment(AppModel.self) private var model

    private var browser: BrowserModel { model.browser }

    var body: some View {
        Group {
            if let selected = browser.selectedVersions.first, browser.selection.count == 1 {
                List {
                    header(selected).listRowSeparator(.hidden)
                    if selected.kind != .folder {
                        Section("Versions") {
                            ForEach(browser.versions, id: \.versionID) { VersionRow(version: $0) }
                        }
                    }
                }
                .listStyle(.inset)
            } else {
                ContentUnavailableView(
                    browser.selection.isEmpty ? "No Selection" : "\(browser.selection.count) Items Selected",
                    systemImage: "clock.arrow.circlepath",
                    description: Text("Select a file to see its older versions.")
                )
            }
        }
        .task(id: [browser.selectedPath, browser.snapshots.last?.id]) { await browser.loadVersions() }
    }

    private func header(_ entry: Entry) -> some View {
        VStack(spacing: 6) {
            Image(nsImage: entry.icon)
                .resizable()
                .frame(width: 64, height: 64)
                .accessibilityHidden(true)
            Text(entry.name).font(.headline).multilineTextAlignment(.center)
            Text(entry.folder.friendlyPath)
                .font(.callout)
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .truncationMode(.middle)
            Button("Restore…") { model.restorer.restore([entry]) }
                .disabled(model.restorer.isRestoring)
                .padding(.top, 4)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 8)
    }
}

private struct VersionRow: View {
    let version: Entry
    @Environment(AppModel.self) private var model

    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(version.modified.finderStyle)
                Text(detail).font(.callout).foregroundStyle(.secondary)
            }
            Spacer(minLength: 4)
            Group {
                Button("Quick Look", systemImage: "eye") { model.restorer.preview(version) }
                    .help("Quick Look")
                Button("Restore…", systemImage: "arrow.counterclockwise") { model.restorer.restore([version]) }
                    .help("Restore this version")
            }
            .labelStyle(.iconOnly)
            .buttonStyle(.borderless)
        }
        .padding(.vertical, 3)
        .accessibilityElement(children: .contain)
        .contextMenu {
            Button("Quick Look", systemImage: "eye") { model.restorer.preview(version) }
            Button("Go to This Backup", systemImage: "calendar") {
                model.open(version)
                model.browser.snapshotID = version.last.id
            }
            Divider()
            Button("Restore…", systemImage: "arrow.counterclockwise") { model.restorer.restore([version]) }
            Button("Restore to Original Folder") { model.restorer.restoreToOriginalFolder([version]) }
        }
    }

    private var detail: String {
        version.isCurrent ? "\(version.sizeText), current" : version.sizeText
    }
}
