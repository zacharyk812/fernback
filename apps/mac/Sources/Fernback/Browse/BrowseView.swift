import FernbackKit
import SwiftUI

/// Files at one point in time, with either timeline.
struct BrowseView: View {
    @Environment(AppModel.self) private var model
    @AppStorage(Preference.timelineLayout) private var layout = TimelineLayout.strip

    private var browser: BrowserModel { model.browser }

    var body: some View {
        Group {
            switch layout {
            case .strip:
                files.safeAreaInset(edge: .bottom, spacing: 0) {
                    if !browser.snapshots.isEmpty { TimelineStrip(browser: browser, now: model.now) }
                }
            case .dates:
                HStack(spacing: 0) {
                    if !browser.snapshots.isEmpty {
                        TimelineDates(browser: browser, now: model.now)
                            .frame(width: 210)
                        Divider()
                    }
                    files
                }
            }
        }
        .navigationTitle(browser.folder?.lastPathName ?? "Files")
        .navigationSubtitle(subtitle)
        .toolbar {
            ToolbarItemGroup(placement: .navigation) {
                Button("Back", systemImage: "chevron.backward") { browser.goBack() }
                    .disabled(!browser.canGoBack)
                Button("Forward", systemImage: "chevron.forward") { browser.goForward() }
                    .disabled(!browser.canGoForward)
            }
        }
    }

    private var files: some View {
        VStack(spacing: 0) {
            FileTable(entries: browser.isPreparing ? [] : browser.entries)
                .overlay { placeholder }
            Divider()
            PathBar(browser: browser)
        }
        .task(id: browser.place) { await browser.loadFolder() }
    }

    private var subtitle: String {
        guard let snapshot = browser.snapshot else { return "" }
        return browser.isLatest ? "Latest backup" : snapshot.time.finderStyle
    }

    @ViewBuilder private var placeholder: some View {
        if browser.isPreparing {
            PreparingView()
        } else if let problem = browser.problem {
            ContentUnavailableView("Can’t Show This Folder", systemImage: "exclamationmark.triangle", description: Text(problem))
        } else if browser.snapshots.isEmpty {
            ContentUnavailableView {
                Label { Text("No Backups Yet") } icon: { Frond(growth: 0.45).frame(height: 64) }
            } description: {
                Text("Your files appear here after the first backup.")
            }
        } else if browser.isLoaded, browser.entries.isEmpty {
            ContentUnavailableView(
                "Nothing Here", systemImage: "folder",
                description: Text("This folder was empty, or didn’t exist, at this time.")
            )
        }
    }
}

struct PreparingView: View {
    var body: some View {
        ContentUnavailableView {
            ProgressView()
            Text("Getting Your Backups Ready").bold()
        } description: {
            Text("This can take a few minutes the first time.")
        }
    }
}

/// Shows where you are. Click a folder to go back up to it.
private struct PathBar: View {
    let browser: BrowserModel

    var body: some View {
        HStack(spacing: 4) {
            ForEach(browser.trail, id: \.self) { path in
                if path != browser.trail.first {
                    Image(systemName: "chevron.forward")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(.tertiary)
                        .accessibilityHidden(true)
                }
                Button { browser.open(path) } label: {
                    Label(path.lastPathName, systemImage: "folder").labelStyle(.titleAndIcon)
                }
                .buttonStyle(.plain)
                .foregroundStyle(path == browser.folder ? .primary : .secondary)
            }
            Spacer()
            Text("^[\(browser.entries.count) item](inflect: true)")
                .foregroundStyle(.secondary)
        }
        .font(.callout)
        .lineLimit(1)
        .padding(.horizontal, 12)
        .frame(height: 28)
    }
}
