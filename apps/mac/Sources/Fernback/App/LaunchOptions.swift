import FernbackKit
import Foundation

struct LaunchOptions {
    enum Mode: Equatable {
        /// Uses the agent inside this app.
        case bundled
        /// Connects to an agent someone else started, in this folder. Never registers anything.
        case development(home: URL)
        case demo(DemoClient.Scenario)
    }

    var mode: Mode
    var isDeveloper: Bool
    var renderFolder: URL?

    static let current = LaunchOptions(
        arguments: CommandLine.arguments, environment: ProcessInfo.processInfo.environment
    )

    init(arguments: [String], environment: [String: String]) {
        let demo = arguments.first { $0 == "--demo" || $0.hasPrefix("--demo=") }
        if let demo {
            mode = .demo(DemoClient.Scenario(rawValue: String(demo.dropFirst("--demo=".count))) ?? .healthy)
        } else if let home = environment["FERNBACK_HOME"], !home.isEmpty {
            mode = .development(home: URL(filePath: home))
        } else {
            mode = .bundled
        }
        isDeveloper = arguments.contains("--developer")
        if let index = arguments.firstIndex(of: "--render"), index + 1 < arguments.count {
            renderFolder = URL(filePath: arguments[index + 1])
        }
    }
}
