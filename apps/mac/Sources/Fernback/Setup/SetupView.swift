import SwiftUI

struct SetupView: View {
    @State private var setup: SetupModel

    init(model: AppModel) {
        _setup = State(initialValue: SetupModel(model: model))
    }

    var body: some View {
        SetupContent(setup: setup)
    }
}

struct SetupContent: View {
    @Bindable var setup: SetupModel

    var body: some View {
        VStack(spacing: 0) {
            Group {
                switch setup.step {
                case .welcome: WelcomeStep()
                case .destination: DestinationStep(setup: setup)
                case .folders: FoldersStep(setup: setup)
                case .password: PasswordStep(setup: setup)
                case .access: AccessStep()
                }
            }
            .frame(maxWidth: 520, maxHeight: .infinity)
            .frame(maxWidth: .infinity)
            buttons
        }
        .navigationTitle("Set Up Fernback")
        .alert("Setup Didn’t Finish", isPresented: Binding { setup.failure != nil } set: { if !$0 { setup.failure = nil } }) {
            Button("OK") {}
        } message: {
            Text(setup.failure ?? "")
        }
        .alert("This Folder Already Has a Backup", isPresented: $setup.asksAboutExisting) {
            Button("Use Existing Backup") { setup.useExisting() }
            Button("Choose Another Drive") { setup.step = .destination }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text(existingBackupMessage)
        }
    }

    private var existingBackupMessage: String {
        "To carry on with it, you need its password. Only one computer can use a backup, "
            + "so stop using it on any other computer first."
    }

    private var buttons: some View {
        HStack {
            if setup.step != .welcome {
                Button("Back") { setup.goBack() }.disabled(setup.isWorking)
            }
            Spacer()
            if setup.isWorking { ProgressView().controlSize(.small).padding(.trailing, 6) }
            Button(nextTitle) { Task { await setup.goForward() } }
                .buttonStyle(.borderedProminent)
                .keyboardShortcut(.defaultAction)
                .disabled(!setup.canContinue)
        }
        .controlSize(.large)
        .padding(20)
    }

    private var nextTitle: String {
        switch setup.step {
        case .welcome: "Get Started"
        case .access: "Start Backing Up"
        default: "Continue"
        }
    }
}

/// A title, a sentence, and the choices.
struct SetupPage<Content: View>: View {
    let title: String
    let text: String
    @ViewBuilder var content: Content

    var body: some View {
        VStack(spacing: 0) {
            VStack(spacing: 8) {
                Text(title).font(.largeTitle.bold()).accessibilityAddTraits(.isHeader)
                Text(text).foregroundStyle(.secondary)
            }
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.top, 32)
            .padding(.horizontal, 20)
            Form { content }
                .formStyle(.grouped)
                .scrollContentBackground(.hidden)
        }
    }
}
