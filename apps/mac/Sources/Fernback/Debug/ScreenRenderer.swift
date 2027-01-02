#if DEBUG
import FernbackKit
import SwiftUI

/// Draws the main screens to PNG files, from windows far outside the visible desktop.
/// Needs no screen recording permission: it only draws this app's own views.
enum ScreenRenderer {
    static func run(into folder: URL) -> Never {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        Task {
            do {
                try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
                for appearance in [NSAppearance.Name.aqua, .darkAqua] {
                    try await withThrowingTaskGroup { group in
                        for screen in Screen.all {
                            group.addTask { try await draw(screen, appearance, into: folder) }
                        }
                        try await group.waitForAll()
                    }
                }
                exit(0)
            } catch {
                print("Can't draw the screens: \(error.localizedDescription)")
                exit(1)
            }
        }
        app.run()
        exit(0)
    }

    private static func draw(_ screen: Screen, _ appearance: NSAppearance.Name, into folder: URL) async throws {
        let model = AppModel(mode: .demo(screen.scenario))
        let updates = Task { await model.run() }
        defer { updates.cancel() }
        try await Task.sleep(for: .milliseconds(150))
        screen.prepare(model)

        let suite = "fernback-render-\(screen.name)"
        let defaults = UserDefaults(suiteName: suite)!
        defer { defaults.removePersistentDomain(forName: suite) }
        let view = screen.view(model).environment(model).defaultAppStorage(defaults)
            .environment(\.controlActiveState, .key)

        let window = OffscreenWindow(size: screen.size, isResizable: !screen.fitsContent)
        window.appearance = NSAppearance(named: appearance)
        let host = NSHostingController(rootView: view)
        host.sceneBridgingOptions = .all
        window.contentViewController = host
        if !screen.fitsContent {
            host.sizingOptions = []
            window.setContentSize(screen.size)
        }
        window.setFrameOrigin(NSPoint(x: -20_000, y: -20_000))
        window.orderFrontRegardless()
        defer { window.close() }
        try await Task.sleep(for: .seconds(3))

        let name = "\(screen.name)-\(appearance == .aqua ? "light" : "dark").png"
        guard let png = window.png() else { throw CocoaError(.fileWriteUnknown) }
        try png.write(to: folder.appending(path: name))
        print(name)
    }
}

/// Looks active without taking the keyboard, and may sit off every display.
private final class OffscreenWindow: NSWindow {
    init(size: CGSize, isResizable: Bool) {
        var style: StyleMask = [.titled, .closable, .miniaturizable, .fullSizeContentView]
        if isResizable { style.insert(.resizable) }
        super.init(contentRect: CGRect(origin: .zero, size: size), styleMask: style, backing: .buffered, defer: false)
        isReleasedWhenClosed = false
        animationBehavior = .none
    }

    override var isKeyWindow: Bool { true }
    override var isMainWindow: Bool { true }
    override func constrainFrameRect(_ frame: NSRect, to screen: NSScreen?) -> NSRect { frame }

    // AppKit asks these private methods whether to use active colors. Debug builds only.
    @objc(_hasActiveAppearance) var hasActiveAppearance: Bool { true }
    @objc(_hasKeyAppearance) var hasKeyAppearance: Bool { true }
    @objc(_hasMainAppearance) var hasMainAppearance: Bool { true }

    /// The finished window, with its materials, at 2x. macOS lets an app copy its own windows
    /// without permission, but the function is hidden from new SDKs, so look it up by name.
    func png() -> Data? {
        typealias Copy = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
        guard let symbol = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGWindowListCreateImage") else { return nil }
        let copy = unsafeBitCast(symbol, to: Copy.self)
        let onlyThisWindow: UInt32 = 1 << 3, withoutShadow: UInt32 = 1 << 0, fullResolution: UInt32 = 1 << 3
        guard let image = copy(.null, onlyThisWindow, UInt32(windowNumber), withoutShadow | fullResolution)
        else { return nil }
        return NSBitmapImageRep(cgImage: image.takeRetainedValue()).representation(using: .png, properties: [:])
    }
}

private struct Screen {
    var name: String
    var scenario = DemoClient.Scenario.healthy
    var size = CGSize(width: 1100, height: 700)
    var fitsContent = false
    var prepare: (AppModel) -> Void = { _ in }
    var view: (AppModel) -> AnyView = { _ in AnyView(MainView()) }

    static let all: [Screen] = [
        Screen(name: "overview"),
        Screen(name: "overview-small", size: CGSize(width: 760, height: 1300)),
        Screen(name: "overview-backing-up", scenario: .working),
        Screen(name: "overview-first-backup", scenario: .preparing, size: CGSize(width: 760, height: 620), prepare: { firstBackup($0) }),
        Screen(name: "overview-problems", scenario: .problems),
        Screen(name: "overview-unplugged", scenario: .unplugged),
        Screen(name: "browse", prepare: { browse($0) }),
        Screen(name: "browse-preparing", scenario: .preparing, prepare: { $0.open(.folder(DemoFile.sources[0])) }),
        Screen(name: "search", prepare: { $0.browser.searchText = "chapter" }),
        Screen(name: "agent-off", scenario: .stopped),
        setup("welcome", .welcome), setup("destination", .destination), setup("folders", .folders),
        setup("password", .password), setup("access", .access),
        settings("general") { GeneralSettings() },
        settings("folders") { FolderSettings() },
        settings("skipped") { SkippedSettings() },
    ]

    private static func firstBackup(_ model: AppModel) {
        guard var status = model.status else { return }
        status.lastBackup = nil
        status.lastProof = nil
        status.progress = .init(files: 41_200, bytes: 9_800_000_000)
        model.receive(status)
    }

    /// An older backup, with a file that has several versions.
    private static func browse(_ model: AppModel) {
        model.open(.folder(DemoFile.sources[0]))
        Task {
            let browser = model.browser
            while browser.snapshots.isEmpty { try? await Task.sleep(for: .milliseconds(50)) }
            browser.snapshotID = browser.snapshots.dropLast(27).last?.id
            browser.selection = [DemoFile.sources[0] + "/Garden plan.txt"]
        }
    }

    private static func setup(_ name: String, _ step: SetupModel.Step) -> Screen {
        Screen(name: "setup-\(name)", scenario: .new, size: CGSize(width: 860, height: 600)) { _ in } view: { model in
            let setup = SetupModel(model: model)
            setup.step = step
            setup.destination = setup.drives.first?.url
            return AnyView(SetupContent(setup: setup))
        }
    }

    private static func settings(_ name: String, @ViewBuilder _ content: @escaping () -> some View) -> Screen {
        Screen(name: "settings-\(name)", fitsContent: true) { _ in } view: { _ in
            AnyView(content().frame(width: 480).fixedSize(horizontal: false, vertical: true)
                .navigationTitle(name.capitalized))
        }
    }
}
#endif
