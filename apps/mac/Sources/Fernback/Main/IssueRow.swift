import FernbackKit
import SwiftUI

struct IssueRow: View {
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
