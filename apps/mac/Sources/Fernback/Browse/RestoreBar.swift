import SwiftUI

/// Says what a restore is doing, and where the files went.
struct RestoreBar: View {
    let restorer: Restorer

    var body: some View {
        if let activity = restorer.activity {
            HStack(spacing: 10) {
                switch activity {
                case .restoring(let names):
                    ProgressView().controlSize(.small)
                    Text("Restoring \(names)…")
                case .waiting:
                    ProgressView().controlSize(.small)
                    Text("Getting your backups ready…")
                    Button("Cancel") { restorer.dismiss() }
                case .preparingPreview(let name):
                    ProgressView().controlSize(.small)
                    Text("Getting “\(name)” from the backup…")
                    Button("Cancel") { restorer.dismiss() }
                case .restored(let names, let places):
                    Image(systemName: "checkmark.circle.fill").foregroundStyle(.tint)
                        .accessibilityHidden(true)
                    Text("Restored \(names)")
                    Button("Show in Finder") { NSWorkspace.shared.activateFileViewerSelecting(places) }
                    Button("Close", systemImage: "xmark") { restorer.dismiss() }
                        .labelStyle(.iconOnly)
                        .buttonStyle(.borderless)
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .glassEffect(in: .capsule)
            .padding(.bottom, 12)
            .transition(.opacity)
        }
    }
}
