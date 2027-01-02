import Foundation

/// How the agent is doing. See docs/api.md.
public struct AgentStatus: Decodable, Sendable, Equatable {
    public enum Phase: String, Sendable {
        case idle
        case backingUp = "backing_up"
        case proving
        case cleaningUp = "cleaning_up"
        case waitingForDrive = "waiting_for_drive"
        case waitingForPower = "waiting_for_power"
        case waitingToRetry = "waiting_to_retry"
        case unknown

        public var isWorking: Bool { [.backingUp, .proving, .cleaningUp].contains(self) }
    }

    /// How far a full backup is.
    public struct Progress: Decodable, Sendable, Equatable {
        public var files: Int
        public var bytes: Int64
        /// Nil while the agent is still counting.
        public var totalBytes: Int64?
        public var secondsLeft: Int?

        public init(files: Int, bytes: Int64, totalBytes: Int64? = nil, secondsLeft: Int? = nil) {
            self.files = files
            self.bytes = bytes
            self.totalBytes = totalBytes
            self.secondsLeft = secondsLeft
        }

        public var fraction: Double? {
            guard let totalBytes, totalBytes > 0 else { return nil }
            return min(Double(bytes) / Double(totalBytes), 1)
        }
    }

    public struct ProofFailure: Decodable, Sendable, Equatable {
        public var path: String
        public var error: String

        public init(path: String, error: String) {
            self.path = path
            self.error = error
        }
    }

    public struct Problem: Decodable, Sendable, Hashable {
        /// Stays the same, so advice can depend on it.
        public var code: String
        /// Written for the user.
        public var message: String

        public init(code: String, message: String) {
            self.code = code
            self.message = message
        }
    }

    public var apiVersion = 1
    public var isSetUp = false
    public var phase = Phase.idle
    /// Nil except during a full backup.
    public var progress: Progress?
    public var repo: String?
    public var isConnected = false
    public var driveFree: Int64?
    public var driveTotal: Int64?
    public var sources: [String] = []
    public var excludes: [String] = []
    public var lastBackup: Date?
    public var nextBackup: Date?
    public var lastAttempt: Date?
    public var failures = 0
    public var error: String?
    public var lastProof: Date?
    public var provenFiles = 0
    public var proofFailures: [ProofFailure] = []
    public var unreadable: [String] = []
    public var warnings: [String] = []
    public var lastCleanup: Date?
    public var problems: [Problem] = []

    public init() {}

    private enum CodingKeys: String, CodingKey {
        case apiVersion, isSetUp, phase, progress, repo, isConnected, driveFree, driveTotal, sources, excludes
        case lastBackup, nextBackup, lastAttempt, failures, error, lastProof, provenFiles
        case proofFailures, unreadable, warnings, lastCleanup, problems
    }

    public init(from decoder: any Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        apiVersion = try values.decode(Int.self, forKey: .apiVersion)
        isSetUp = try values.decode(Bool.self, forKey: .isSetUp)
        phase = Phase(rawValue: try values.decode(String.self, forKey: .phase)) ?? .unknown
        // Before setup, the other fields mean nothing and may be missing.
        guard isSetUp else { return }
        progress = try values.decodeIfPresent(Progress.self, forKey: .progress)
        repo = try values.decodeIfPresent(String.self, forKey: .repo)
        isConnected = try values.decode(Bool.self, forKey: .isConnected)
        driveFree = try values.decodeIfPresent(Int64.self, forKey: .driveFree)
        driveTotal = try values.decodeIfPresent(Int64.self, forKey: .driveTotal)
        sources = try values.decode([String].self, forKey: .sources)
        excludes = try values.decode([String].self, forKey: .excludes)
        lastBackup = try values.decodeIfPresent(Date.self, forKey: .lastBackup)
        nextBackup = try values.decodeIfPresent(Date.self, forKey: .nextBackup)
        lastAttempt = try values.decodeIfPresent(Date.self, forKey: .lastAttempt)
        failures = try values.decodeIfPresent(Int.self, forKey: .failures) ?? 0
        error = try values.decodeIfPresent(String.self, forKey: .error)
        lastProof = try values.decodeIfPresent(Date.self, forKey: .lastProof)
        provenFiles = try values.decodeIfPresent(Int.self, forKey: .provenFiles) ?? 0
        proofFailures = try values.decodeIfPresent([ProofFailure].self, forKey: .proofFailures) ?? []
        unreadable = try values.decodeIfPresent([String].self, forKey: .unreadable) ?? []
        warnings = try values.decodeIfPresent([String].self, forKey: .warnings) ?? []
        lastCleanup = try values.decodeIfPresent(Date.self, forKey: .lastCleanup)
        // Required: without it, "protected" could be wrong.
        problems = try values.decode([Problem].self, forKey: .problems)
    }
}
