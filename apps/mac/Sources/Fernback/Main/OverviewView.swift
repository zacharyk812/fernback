import FernbackKit
import SwiftUI

struct OverviewView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        Form {
            if let status = model.status, let health = model.health {
                Section { HealthHeader(status: status, health: health) }
                let issues = Issue.all(in: status)
                if !issues.isEmpty {
                    Section { ForEach(issues) { IssueRow(issue: $0) } }
                }
                drive(status)
                restoreTest(status)
                history
            }
        }
        .formStyle(.grouped)
        .navigationTitle("Overview")
    }

    private func drive(_ status: AgentStatus) -> some View {
        Section("Backup Drive") {
            HStack(spacing: 12) {
                Image(systemName: status.isConnected ? "externaldrive.fill" : "externaldrive.badge.xmark")
                    .font(.title)
                    .foregroundStyle(.secondary)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Text((status.repo ?? "").driveName).help(status.repo ?? "")
                        Spacer()
                        Text(space(status)).foregroundStyle(.secondary)
                    }
                    if let free = status.driveFree, let total = status.driveTotal, total > 0 {
                        ProgressView(value: Double(max(total - free, 0)), total: Double(total))
                            .tint(Double(free) / Double(total) < 0.1 ? .orange : .accentColor)
                            .accessibilityLabel("Drive space used")
                    }
                }
            }
            .padding(.vertical, 4)
        }
    }

    private func space(_ status: AgentStatus) -> String {
        guard status.isConnected else { return "Not connected" }
        guard let free = status.driveFree, let total = status.driveTotal else { return "" }
        return "\(free.fileSize) free of \(total.fileSize)"
    }

    private func restoreTest(_ status: AgentStatus) -> some View {
        Section {
            LabeledContent {
                Button("Test Now") { model.testRestore() }.disabled(!model.canTest)
            } label: {
                if let last = status.lastProof {
                    Text("^[\(status.provenFiles) file](inflect: true) restored and checked")
                    Text(last.finderStyle)
                } else {
                    Text("Not tested yet")
                }
            }
        } header: {
            Text("Restore Test")
        } footer: {
            Text("Once a day, Fernback restores a few random files and compares them with the originals.")
        }
    }

    @ViewBuilder private var history: some View {
        let snapshots = model.browser.snapshots
        if let oldest = snapshots.first {
            Section("History") {
                LabeledContent("Backups you can go back to", value: snapshots.count.formatted())
                LabeledContent("Oldest backup", value: oldest.time.finderStyle)
            }
        }
    }
}

private struct HealthHeader: View {
    let status: AgentStatus
    let health: Health
    @Environment(AppModel.self) private var model

    private var isWell: Bool { health == .protected || health == .noBackupYet }

    var body: some View {
        HStack(spacing: 18) {
            GrowingFrond(isGrowing: status.phase.isWorking, growth: health == .noBackupYet ? 0.45 : 1)
                .foregroundStyle(isWell ? AnyShapeStyle(Color.fern) : AnyShapeStyle(.secondary))
                .frame(height: 76)
            VStack(alignment: .leading, spacing: 4) {
                Text(health.title).font(.title2.bold())
                let text = StatusText(model)
                Text([text.lastBackup, text.activity].compactMap(\.self).joined(separator: "\n"))
                    .foregroundStyle(.secondary)
                    .help(times)
            }
            .accessibilityElement(children: .combine)
            Spacer()
            Button("Back Up Now") { model.backUpNow() }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(!model.canBackUp)
        }
        .padding(.vertical, 8)
    }

    private var times: String {
        [status.lastBackup.map { "Last backup: \($0.finderStyle)" }, status.nextBackup.map { "Next backup: \($0.finderStyle)" }]
            .compactMap(\.self).joined(separator: "\n")
    }
}

private struct IssueRow: View {
    let issue: Issue
    @Environment(AppModel.self) private var model
    @Environment(\.openURL) private var openURL

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            Image(systemName: issue.isProblem ? "exclamationmark.triangle.fill" : "info.circle.fill")
                .foregroundStyle(issue.isProblem ? AnyShapeStyle(.orange) : AnyShapeStyle(.secondary))
                .font(.title3)
                .accessibilityLabel(issue.isProblem ? "Problem" : "Note")
            VStack(alignment: .leading, spacing: 4) {
                Text(issue.title).font(.headline)
                if let advice = issue.advice { Text(advice).foregroundStyle(.secondary) }
                if !issue.details.isEmpty {
                    DisclosureGroup("Details") {
                        ForEach(issue.details, id: \.self) { detail in
                            Text(detail)
                                .font(.callout)
                                .textSelection(.enabled)
                                .frame(maxWidth: .infinity, alignment: .leading)
                        }
                    }
                }
            }
            Spacer()
            action
        }
        .padding(.vertical, 4)
    }

    @ViewBuilder private var action: some View {
        switch issue.action {
        case .backUp: Button("Try Again") { model.backUpNow() }.disabled(!model.canBackUp)
        case .testRestore: Button("Test Again") { model.testRestore() }.disabled(!model.canTest)
        case .openFullDiskAccess: Button("Open Settings…") { openURL(Links.fullDiskAccess) }
        case nil: EmptyView()
        }
    }
}
