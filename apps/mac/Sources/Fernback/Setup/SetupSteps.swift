import SwiftUI

struct WelcomeStep: View {
    @State private var growth = 0.1

    var body: some View {
        VStack(spacing: 20) {
            GrowingFrond(isGrowing: false, growth: growth)
                .foregroundStyle(Color.fern)
                .frame(height: 150)
                .onAppear { growth = 1 }
            VStack(spacing: 8) {
                Text("Everything Grows Back").font(.largeTitle.bold()).accessibilityAddTraits(.isHeader)
                Text("Fernback backs up your files every hour, and regularly checks that they can be restored.")
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 380)
            }
        }
    }
}

struct DestinationStep: View {
    @Bindable var setup: SetupModel
    @State private var isChoosing = false

    var body: some View {
        SetupPage(
            title: "Choose a Backup Drive",
            text: "Fernback makes its own folder on the drive and leaves your other files alone."
        ) {
            Section {
                Picker("Drive", selection: $setup.destination) {
                    ForEach(setup.drives) { drive in
                        DriveLabel(drive: drive).tag(drive.url as URL?)
                    }
                    if let other = setup.destination, !setup.drives.contains(where: { $0.url == other }) {
                        Label(other.path.friendlyPath, systemImage: "folder").tag(other as URL?)
                    }
                }
                .pickerStyle(.radioGroup)
                .labelsHidden()
                if setup.drives.isEmpty {
                    Label("Connect an external drive", systemImage: "externaldrive.badge.plus")
                        .foregroundStyle(.secondary)
                }
                Button("Choose Another Folder…") { isChoosing = true }
            } footer: {
                if let problem = setup.destinationProblem ?? setup.destinationWarning {
                    Label(problem, systemImage: "exclamationmark.triangle.fill")
                        .symbolRenderingMode(.multicolor)
                }
            }
        }
        .fileImporter(isPresented: $isChoosing, allowedContentTypes: [.folder]) { result in
            if case .success(let folder) = result { setup.destination = folder }
        }
        .task {
            // Notice a drive that's connected while this is open.
            while !Task.isCancelled {
                setup.refreshDrives()
                try? await Task.sleep(for: .seconds(2))
            }
        }
    }
}

private struct DriveLabel: View {
    let drive: Drive

    var body: some View {
        Label {
            VStack(alignment: .leading) {
                Text(drive.name)
                Text("\(drive.free.fileSize) free of \(drive.total.fileSize)")
                    .font(.callout)
                    .foregroundStyle(.secondary)
            }
        } icon: {
            Image(systemName: "externaldrive.fill").foregroundStyle(.secondary)
        }
        .padding(.vertical, 4)
    }
}

struct FoldersStep: View {
    @Bindable var setup: SetupModel

    var body: some View {
        SetupPage(
            title: "Choose What to Back Up",
            text: "Your home folder has your documents, photos, and settings. You can change this later."
        ) {
            FolderList(folders: setup.folders) { setup.addFolders($0) } remove: { path in
                setup.folders.removeAll { $0 == path }
            }
            if let problem = setup.destinationProblem {
                Label(problem, systemImage: "exclamationmark.triangle.fill").symbolRenderingMode(.multicolor)
            }
        }
    }
}

struct PasswordStep: View {
    @Bindable var setup: SetupModel

    var body: some View {
        if setup.usesExisting {
            SetupPage(
                title: "Enter the Backup’s Password",
                text: "It’s the password you chose when you first set up this backup."
            ) {
                SecureField("Password", text: $setup.password)
            }
        } else {
            SetupPage(
                title: "Create a Password",
                text: "Your backup is encrypted, so nobody can read it without this password."
            ) {
                Section {
                    SecureField("Password", text: $setup.password)
                    SecureField("Confirm password", text: $setup.confirmation)
                } footer: {
                    if let problem = setup.passwordProblem { Text(problem).foregroundStyle(.red) }
                }
                Section { PasswordWarning(isUnderstood: $setup.knowsPasswordIsFinal) }
            }
        }
    }
}

private struct PasswordWarning: View {
    @Binding var isUnderstood: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Label {
                VStack(alignment: .leading, spacing: 4) {
                    Text("This password can’t be recovered").font(.headline)
                    Text("If you forget it, nobody can open your backup, including Fernback. "
                        + "Keep a copy somewhere other than this Mac.")
                        .foregroundStyle(.secondary)
                }
            } icon: {
                Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.orange)
            }
            Toggle("I’ve saved my password somewhere safe", isOn: $isUnderstood)
                .toggleStyle(.checkbox)
        }
        .padding(.vertical, 4)
    }
}

struct AccessStep: View {
    @Environment(\.openURL) private var openURL

    var body: some View {
        SetupPage(
            title: "Allow Full Disk Access",
            text: "macOS keeps apps out of Mail, Messages, and some other folders. To back those up, Fernback needs your permission."
        ) {
            Section {
                LabeledContent("Open Privacy & Security settings") {
                    Button("Open Settings…") { openURL(Links.fullDiskAccess) }
                }
                LabeledContent {
                    Image(nsImage: NSApp.applicationIconImage)
                        .resizable()
                        .frame(width: 44, height: 44)
                        .draggable(Bundle.main.bundleURL)
                        .accessibilityLabel("Fernback app")
                } label: {
                    Text("Turn on Fernback")
                    Text("If it isn’t in the list, drag this icon there.")
                }
            } footer: {
                Text("You can do this later. Fernback tells you if it can’t read something.")
            }
        }
    }
}
