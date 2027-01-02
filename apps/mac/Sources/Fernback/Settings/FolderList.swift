import SwiftUI

/// Folders to back up, with buttons to add and remove. Goes in a grouped form.
struct FolderList: View {
    let folders: [String]
    let add: ([URL]) -> Void
    let remove: (String) -> Void
    @State private var isChoosing = false

    var body: some View {
        Section {
            ForEach(folders, id: \.self) { path in
                HStack {
                    Image(nsImage: NSWorkspace.shared.icon(for: .folder))
                        .resizable()
                        .frame(width: 24, height: 24)
                        .accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(path.lastPathName)
                        Text(path.friendlyPath).font(.callout).foregroundStyle(.secondary)
                    }
                    Spacer()
                    Button("Remove \(path.lastPathName)", systemImage: "minus.circle") { remove(path) }
                        .labelStyle(.iconOnly)
                        .buttonStyle(.borderless)
                        .disabled(folders.count == 1)
                        .help(folders.count == 1 ? "Keep at least one folder" : "Stop backing up this folder")
                }
            }
            Button("Add Folder…") { isChoosing = true }
        }
        .fileImporter(isPresented: $isChoosing, allowedContentTypes: [.folder], allowsMultipleSelection: true) { result in
            if case .success(let urls) = result { add(urls) }
        }
    }
}
