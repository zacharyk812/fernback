import FernbackKit
import SwiftUI

struct OverviewView: View {
    @Environment(AppModel.self) private var model
    @State private var width = 800.0

    var body: some View {
        ScrollView {
            if let status = model.status, let health = model.health {
                VStack(alignment: .leading, spacing: 22) {
                    HealthHeader(status: status, health: health, isCompact: width < 640)
                    issues(status)
                    if !model.browser.snapshots.isEmpty { TimelineCard() }
                    folders
                    details(status)
                }
                .frame(maxWidth: 960)
                .onGeometryChange(for: Double.self) { $0.size.width } action: { width = $0 }
                .padding(.horizontal, 20)
                .padding(.top, 8)
                .padding(.bottom, 24)
                .frame(maxWidth: .infinity)
            }
        }
        .navigationTitle("Overview")
    }

    @ViewBuilder private func issues(_ status: AgentStatus) -> some View {
        let issues = Issue.all(in: status)
        if !issues.isEmpty {
            VStack(spacing: 8) {
                ForEach(issues) { issue in
                    if issue.id != issues.first?.id { Divider() }
                    IssueRow(issue: issue)
                }
            }
            .card()
        }
    }

    private var folders: some View {
        let roots = model.browser.roots
        let columns = min(max(roots.count, 1), max(Int(width / 200), 1))
        return Titled("Backed Up") {
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 12), count: columns), spacing: 12) {
                ForEach(roots, id: \.self) { FolderCard(path: $0) }
            }
        } note: {
            EditFoldersButton().buttonStyle(.link).foregroundStyle(.tint)
        }
    }

    @ViewBuilder private func details(_ status: AgentStatus) -> some View {
        let cards = VStack(alignment: .leading, spacing: 22) {
            DriveCard(status: status)
            RestoreTestCard(status: status)
        }
        if model.digest.recent.isEmpty {
            cards
        } else if width < 640 {
            RecentCard()
            cards
        } else {
            HStack(alignment: .top, spacing: 16) {
                RecentCard().frame(maxWidth: .infinity)
                cards.frame(width: (width - 16) * 0.42)
            }
        }
    }
}

// MARK: Status

private struct HealthHeader: View {
    let status: AgentStatus
    let health: Health
    let isCompact: Bool
    @Environment(AppModel.self) private var model

    private var isWell: Bool { health == .protected || health == .noBackupYet }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            summary
            if status.phase == .backingUp { BackupProgress(status: status) }
        }
        .padding(.horizontal, isCompact ? 2 : 8)
        .padding(.vertical, 6)
        .card(tint: isWell ? .fern : .orange)
    }

    private var summary: some View {
        HStack(spacing: isCompact ? 14 : 20) {
            GrowingFrond(isGrowing: status.phase.isWorking, growth: health == .noBackupYet ? 0.45 : 1)
                .foregroundStyle(isWell ? AnyShapeStyle(Color.fern) : AnyShapeStyle(.secondary))
                .frame(height: isCompact ? 68 : 84)
            VStack(alignment: .leading, spacing: 4) {
                Text(health.title).font(isCompact ? .title2.bold() : .title.bold())
                let text = StatusText(model)
                Text([text.lastBackup, text.activity].compactMap(\.self).joined(separator: "\n"))
                    .font(isCompact ? .body : .title3)
                    .foregroundStyle(.secondary)
                    .help(times)
            }
            .accessibilityElement(children: .combine)
            Spacer(minLength: 0)
            Button("Back Up Now") { model.backUpNow() }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(!model.canBackUp)
        }
    }

    private var times: String {
        [status.lastBackup.map { "Last backup: \($0.finderStyle)" }, status.nextBackup.map { "Next backup: \($0.finderStyle)" }]
            .compactMap(\.self).joined(separator: "\n")
    }
}

private struct BackupProgress: View {
    let status: AgentStatus

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            ProgressView(value: status.progress?.fraction).progressViewStyle(.linear).accessibilityLabel("Backup progress")
            if let progress = status.progress {
                Text(progress.summary).monospacedDigit().foregroundStyle(.secondary)
            }
            if status.lastBackup == nil {
                Text("You can keep using your Mac, and close this window.").foregroundStyle(.secondary)
            }
        }
        .font(.callout)
    }
}

// MARK: Cards

/// Every backup. Drag to pick one, then look around in it.
private struct TimelineCard: View {
    @Environment(AppModel.self) private var model

    private var browser: BrowserModel { model.browser }

    var body: some View {
        Titled("Timeline") {
            VStack(spacing: 10) {
                HStack {
                    Text(browser.snapshot?.time.finderStyle ?? "")
                        .font(.title3.weight(.medium))
                        .monospacedDigit()
                        .contentTransition(.numericText())
                    if browser.isLatest { Text("Latest").foregroundStyle(.secondary) }
                    Spacer()
                    Button("Browse Files") { if let snapshot = browser.snapshot { model.open(snapshot) } }
                        .help("Show your files as they were in this backup")
                }
                TimelineTrack(browser: browser, now: model.now)
            }
            .card()
        } note: {
            Text(summary)
        }
    }

    private var summary: String {
        let count = browser.snapshots.count
        guard count > 1, let oldest = browser.snapshots.first else { return "1 backup" }
        return "\(count.formatted()) backups since \(oldest.time.formatted(date: .long, time: .omitted))"
    }
}

/// Opens the settings for what's backed up.
struct EditFoldersButton: View {
    @AppStorage(Preference.settingsTab) private var tab = SettingsTab.general
    @Environment(\.openSettings) private var openSettings

    var body: some View {
        Button("Edit Folders…") {
            tab = .folders
            openSettings()
        }
        .help("Choose which folders are backed up")
    }
}

private struct FolderCard: View {
    let path: String
    @Environment(AppModel.self) private var model

    var body: some View {
        Button { model.open(.folder(path)) } label: {
            HStack(spacing: 12) {
                Image(systemName: path.folderSymbol)
                    .font(.title2)
                    .foregroundStyle(.tint)
                    .frame(width: 30)
                VStack(alignment: .leading, spacing: 2) {
                    Text(path.lastPathName).font(.headline).lineLimit(1).truncationMode(.middle)
                    Text(size).font(.callout).foregroundStyle(.secondary).lineLimit(1)
                }
                Spacer(minLength: 0)
            }
        }
        .buttonStyle(CardButtonStyle())
        .help(path.friendlyPath)
    }

    private var size: LocalizedStringKey {
        guard let size = model.digest.sizes[path] else { return "\(path.friendlyPath)" }
        return "^[\(size.files) file](inflect: true), \(size.bytes.fileSize)"
    }
}

private struct RecentCard: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        Titled("Recently Changed") {
            VStack(spacing: 2) {
                ForEach(model.digest.recent) { entry in
                    Button { open(entry) } label: { row(entry) }
                        .buttonStyle(RowButtonStyle())
                        .help("Show \(entry.path.friendlyPath)")
                }
            }
            .card(padding: 6)
        }
    }

    private func row(_ entry: Entry) -> some View {
        HStack(spacing: 10) {
            Image(nsImage: entry.icon).resizable().frame(width: 28, height: 28).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 1) {
                Text(entry.name).lineLimit(1).truncationMode(.middle)
                Text(entry.folder.friendlyPath)
                    .font(.callout).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle)
            }
            Spacer(minLength: 12)
            Text(entry.modified.ago(from: model.now)).font(.callout).foregroundStyle(.secondary).fixedSize()
        }
    }

    private func open(_ entry: Entry) {
        model.browser.snapshotID = nil
        model.open(entry)
    }
}

private struct DriveCard: View {
    let status: AgentStatus

    var body: some View {
        Titled("Backup Drive") {
            HStack(spacing: 14) {
                Image(systemName: status.isConnected ? "externaldrive.fill" : "externaldrive.badge.xmark")
                    .font(.largeTitle)
                    .foregroundStyle(.secondary)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 5) {
                    Text((status.repo ?? "").driveName).font(.headline)
                    if let use = status.driveUse {
                        ProgressView(value: use)
                            .tint(status.isDriveNearlyFull ? .orange : .accentColor)
                            .accessibilityLabel("Drive space used")
                    }
                    Text(space).font(.callout).foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .card()
            .help(status.repo ?? "")
        }
    }

    private var space: String {
        guard status.isConnected else { return "Not connected" }
        guard let free = status.driveFree, let total = status.driveTotal else { return "Connected" }
        return "\(free.fileSize) free of \(total.fileSize)"
    }
}

private struct RestoreTestCard: View {
    let status: AgentStatus
    @Environment(AppModel.self) private var model

    var body: some View {
        Titled("Restore Test") {
            VStack(alignment: .leading, spacing: 10) {
                HStack(spacing: 14) {
                    Image(systemName: symbol)
                        .font(.largeTitle)
                        .foregroundStyle(status.proofFailures.isEmpty ? AnyShapeStyle(.secondary) : AnyShapeStyle(.orange))
                        .accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 2) {
                        if let last = status.lastProof {
                            Text("^[\(status.provenFiles) file](inflect: true) checked").font(.headline)
                            Text(last.finderStyle).font(.callout).foregroundStyle(.secondary)
                        } else {
                            Text("Not tested yet").font(.headline)
                        }
                    }
                    Spacer(minLength: 0)
                    Button("Test Now") { model.testRestore() }.disabled(!model.canTest)
                }
                Text("Once a day, Fernback restores a few random files and compares them with the originals.")
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .card()
        }
    }

    private var symbol: String {
        if status.lastProof == nil { return "seal" }
        return status.proofFailures.isEmpty ? "checkmark.seal.fill" : "exclamationmark.triangle.fill"
    }
}
