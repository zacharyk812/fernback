import FernbackKit
import SwiftUI

struct Sidebar: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        List(selection: selection) {
            Label { Text("Overview") } icon: { Image(nsImage: .frond(size: 16)) }.tag(AppModel.Section.overview)
            Section("Backed Up") {
                ForEach(model.browser.roots, id: \.self) { path in
                    Label(path.lastPathName, systemImage: path.folderSymbol)
                        .badge(model.digest.sizes[path].map { Text($0.bytes.fileSize) })
                        .tag(AppModel.Section.folder(path))
                        .help(path.friendlyPath)
                        .contextMenu { EditFoldersButton() }
                }
            }
            let moments = Moment.all(in: model.browser.snapshots, now: model.now)
            if !moments.isEmpty {
                Section("Go Back To") {
                    ForEach(moments) { moment in
                        Button { model.open(moment.snapshot) } label: {
                            Label(moment.name, systemImage: moment == moments.first ? "clock" : "clock.arrow.circlepath")
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .contentShape(.rect)
                        }
                        .buttonStyle(.plain)
                        .badge(Text(moment.snapshot.time.briefly(from: model.now)))
                        .help("Show your files as they were \(moment.snapshot.time.finderStyle)")
                    }
                }
            }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if let status = model.status { DriveFooter(status: status) }
        }
        .navigationSplitViewColumnWidth(min: 200, ideal: 230, max: 320)
    }

    private var selection: Binding<AppModel.Section?> {
        Binding { model.browser.isSearching ? nil : model.section } set: { if let section = $0 { model.open(section) } }
    }
}

/// The drive and what's happening, wherever you are in the window.
private struct DriveFooter: View {
    let status: AgentStatus
    @Environment(AppModel.self) private var model

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                Image(systemName: status.isConnected ? "externaldrive.fill" : "externaldrive.badge.xmark")
                    .foregroundStyle(.secondary)
                    .accessibilityHidden(true)
                Text((status.repo ?? "").driveName).lineLimit(1).truncationMode(.middle)
                Spacer(minLength: 8)
                Text(status.isConnected ? status.driveFree.map { "\($0.fileSize) free" } ?? "" : "Not connected")
                    .foregroundStyle(.secondary)
                    .fixedSize()
            }
            if let use = status.driveUse {
                ProgressView(value: use)
                    .tint(status.isDriveNearlyFull ? .orange : .accentColor)
                    .accessibilityLabel("Drive space used")
            }
            if let activity = StatusText(model).activity {
                Text(activity).foregroundStyle(.secondary).lineLimit(1)
            }
        }
        .font(.callout)
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .overlay(alignment: .top) { Divider().padding(.horizontal, 16) }
        .help(status.repo ?? "")
    }
}
