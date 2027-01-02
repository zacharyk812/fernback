import CoreGraphics
import Foundation
import ImageIO

/// A pretend agent with sample data, for trying the app without backing anything up.
public actor DemoClient: AgentClient {
    public enum Scenario: String, CaseIterable, Sendable {
        case healthy, working, problems, unplugged, preparing, new, stopped
    }

    private let scenario: Scenario
    private let pace: Duration
    private var history: DemoHistory
    private var status: AgentStatus
    private var listeners: [UUID: AsyncThrowingStream<AgentStatus, any Error>.Continuation] = [:]

    public init(_ scenario: Scenario = .healthy, now: Date = .now, pace: Duration = .seconds(3)) {
        self.scenario = scenario
        self.pace = pace
        history = DemoHistory(now: scenario == .unplugged ? now.addingTimeInterval(-3.2 * 86_400) : now)
        status = Self.status(for: scenario, history: history, now: now)
    }

    public nonisolated func statusUpdates() -> AsyncThrowingStream<AgentStatus, any Error> {
        AsyncThrowingStream { updates in
            let id = UUID()
            updates.onTermination = { _ in Task { await self.stopListening(id) } }
            Task { await self.listen(id, updates) }
        }
    }

    /// The sample drive "Travel SSD" already has a backup, to try that path.
    public func setUp(
        repo: String, sources: [String], password: String, useExisting: Bool
    ) async throws -> AgentStatus {
        if repo.contains("Travel SSD"), !useExisting {
            throw AgentError.refused(code: -32003, message: "That folder already has a backup.")
        }
        try await Task.sleep(for: pace / 3)
        let now = Date.now
        status = Self.status(for: .healthy, history: history, now: now)
        status.repo = repo
        status.sources = DemoFile.sources
        status.lastBackup = nil
        status.lastProof = nil
        publish()
        Task { await self.work() }
        return status
    }

    public func changeSettings(sources: [String], excludes: [String]) async throws -> AgentStatus {
        status.sources = sources
        status.excludes = excludes
        publish()
        return status
    }

    public func backUpNow() async throws {
        guard !status.phase.isWorking else { throw Self.busy }
        guard status.isConnected else {
            status.phase = .waitingForDrive
            publish()
            return
        }
        Task { await self.work() }
    }

    public func testRestore() async throws {
        guard !status.phase.isWorking else { throw Self.busy }
        Task { await self.prove() }
    }

    public func snapshots() async throws -> [Snapshot] {
        try checkIsReady()
        return history.snapshots
    }

    public func list(_ path: String, snapshot: String?) async throws -> [Entry] {
        try checkIsReady()
        return try history.list(path, snapshot: snapshot)
    }

    public func history(of path: String) async throws -> [Entry] { history.history(of: path) }

    public func search(_ text: String, limit: Int) async throws -> [Entry] { history.search(text, limit: limit) }

    public func recent(in folder: String, limit: Int) async throws -> [Entry] {
        try checkIsReady()
        return try Array(history.files(under: folder, snapshot: nil).sorted { $0.modified > $1.modified }.prefix(limit))
    }

    public func size(of folder: String) async throws -> FolderSize {
        try checkIsReady()
        let files = try history.files(under: folder, snapshot: nil)
        return FolderSize(files: files.count, bytes: files.reduce(0) { $0 + $1.size })
    }

    public func restore(_ path: String, snapshot: String?, into folder: URL) async throws -> URL {
        try checkIsReady()
        let files = try history.files(under: path, snapshot: snapshot)
        guard !files.isEmpty else {
            throw AgentError.refused(code: -32000, message: "That isn’t in this backup.")
        }
        let target = Self.freeName((path as NSString).lastPathComponent, in: folder)
        for file in files {
            let place = file.path == path ? target : target.appending(path: String(file.path.dropFirst(path.count + 1)))
            try FileManager.default.createDirectory(
                at: place.deletingLastPathComponent(), withIntermediateDirectories: true
            )
            if place.pathExtension == "png" {
                try Self.drawPicture(at: place)
            } else {
                let text = DemoFile.contents(of: file.path, saved: file.modified)
                try Data(text.utf8).write(to: place, options: .withoutOverwriting)
            }
        }
        return target
    }

    /// In the "preparing" demo, the timeline is never ready.
    private func checkIsReady() throws {
        if scenario == .preparing { throw Self.busy }
    }

    private func listen(_ id: UUID, _ updates: AsyncThrowingStream<AgentStatus, any Error>.Continuation) {
        guard scenario != .stopped else {
            updates.finish(throwing: AgentError.notRunning)
            return
        }
        listeners[id] = updates
        updates.yield(status)
    }

    private func stopListening(_ id: UUID) { listeners[id] = nil }

    private func publish() { listeners.values.forEach { $0.yield(status) } }

    private func work() async {
        status.phase = .backingUp
        status.nextBackup = nil
        for step in 0..<20 {
            status.progress = Self.progress(Double(step) / 20)
            publish()
            try? await Task.sleep(for: pace / 20)
        }
        status.progress = nil
        let now = Date.now
        history.addSnapshot(at: now)
        status.lastBackup = now
        status.lastAttempt = now
        status.nextBackup = now.addingTimeInterval(3600)
        status.failures = 0
        status.error = nil
        status.problems.removeAll { $0.code == "no_recent_backup" }
        await prove()
    }

    private func prove() async {
        status.phase = .proving
        publish()
        try? await Task.sleep(for: pace / 2)
        status.phase = .idle
        status.lastProof = .now
        status.provenFiles = 21
        status.proofFailures = []
        status.problems.removeAll { $0.code == "restore_test_failed" }
        publish()
    }

    private static func progress(_ fraction: Double) -> AgentStatus.Progress {
        .init(
            files: Int(90_000 * fraction), bytes: Int64(61e9 * fraction), totalBytes: 61_000_000_000,
            secondsLeft: Int(2300 * (1 - fraction))
        )
    }

    private static let busy = AgentError.refused(code: -32001, message: "Fernback is busy. Try again soon.")

    private static func status(for scenario: Scenario, history: DemoHistory, now: Date) -> AgentStatus {
        var status = AgentStatus()
        guard scenario != .new else { return status }
        status.isSetUp = true
        status.repo = "/Volumes/Backup/Fernback"
        status.isConnected = true
        status.driveFree = 1_212_000_000_000
        status.driveTotal = 2_000_000_000_000
        status.sources = DemoFile.sources
        status.excludes = [".DS_Store", ".Trash", ".Spotlight-V100", ".fseventsd", "node_modules", "Library/Caches"]
        status.lastBackup = history.snapshots.last?.time
        status.lastAttempt = status.lastBackup
        status.nextBackup = status.lastBackup?.addingTimeInterval(3600)
        status.lastProof = now.addingTimeInterval(-5 * 3600)
        status.provenFiles = 21
        status.lastCleanup = now.addingTimeInterval(-9 * 3600)
        switch scenario {
        case .healthy, .new, .stopped: break
        case .working, .preparing:
            status.phase = .backingUp
            status.nextBackup = nil
            status.progress = progress(0.2)
        case .problems:
            status.proofFailures = [
                .init(path: "/Users/ana/Pictures/Iceland/Waterfall.png", error: "was not restored"),
                .init(path: "/Users/ana/Projects/Portfolio/style.css", error: "was not restored"),
            ]
            status.provenFiles = 19
            status.unreadable = [
                "/Users/ana/Documents/Scans: can't be read",
                "/Users/ana/Documents/Tax return.pdf: can't be read",
            ]
            status.problems = [
                .init(code: "restore_test_failed", message: "2 files failed their restore test"),
                .init(code: "unreadable", message: "2 files or folders can't be read, so they aren't backed up"),
            ]
        case .unplugged:
            status.phase = .waitingForDrive
            status.isConnected = false
            status.driveFree = nil
            status.driveTotal = nil
            status.nextBackup = nil
            status.lastAttempt = now
            status.problems = [.init(code: "no_recent_backup", message: "No backup for 3 days")]
        }
        return status
    }

    private static func freeName(_ name: String, in folder: URL) -> URL {
        let base = (name as NSString).deletingPathExtension
        let type = (name as NSString).pathExtension
        for number in 1... {
            let candidate = number == 1 ? name : "\(base) \(number)" + (type.isEmpty ? "" : ".\(type)")
            let place = folder.appending(path: candidate)
            if !FileManager.default.fileExists(atPath: place.path) { return place }
        }
        fatalError("unreachable")
    }

    private static func drawPicture(at place: URL) throws {
        let size = CGSize(width: 1200, height: 800)
        let space = CGColorSpace(name: CGColorSpace.sRGB)!
        let colors = [CGColor(red: 0.11, green: 0.28, blue: 0.36, alpha: 1), CGColor(red: 0.62, green: 0.83, blue: 0.66, alpha: 1)]
        guard let context = CGContext(
            data: nil, width: Int(size.width), height: Int(size.height), bitsPerComponent: 8, bytesPerRow: 0,
            space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ), let gradient = CGGradient(colorsSpace: space, colors: colors as CFArray, locations: nil) else {
            throw CocoaError(.fileWriteUnknown)
        }
        context.drawLinearGradient(gradient, start: .zero, end: CGPoint(x: 0, y: size.height), options: [])
        guard let image = context.makeImage(),
              let file = CGImageDestinationCreateWithURL(place as CFURL, "public.png" as CFString, 1, nil) else {
            throw CocoaError(.fileWriteUnknown)
        }
        CGImageDestinationAddImage(file, image, nil)
        guard CGImageDestinationFinalize(file) else { throw CocoaError(.fileWriteUnknown) }
    }
}
