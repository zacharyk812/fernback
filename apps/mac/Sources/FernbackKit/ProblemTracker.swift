import Foundation

/// Picks out problems the user hasn't been told about yet.
public struct ProblemTracker: Codable, Sendable, Equatable {
    private var known: Set<String> = []

    public init() {}

    /// A problem that goes away and comes back counts as new.
    public mutating func newProblems(in problems: [String]) -> [String] {
        let new = problems.filter { !known.contains(Self.key($0)) }
        known = Set(problems.map(Self.key))
        return new
    }

    /// "No backup for 3 days" and "No backup for 4 days" are the same problem.
    private static func key(_ problem: String) -> String {
        problem.replacing(/\d+/, with: "#")
    }
}
