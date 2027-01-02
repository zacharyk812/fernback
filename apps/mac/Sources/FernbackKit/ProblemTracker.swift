import Foundation

/// Picks out problems the user hasn't been told about yet.
public struct ProblemTracker: Codable, Sendable, Equatable {
    private var known: Set<String> = []

    public init() {}

    /// A problem that goes away and comes back counts as new. One whose message changes doesn't.
    public mutating func newProblems(in problems: [AgentStatus.Problem]) -> [AgentStatus.Problem] {
        let new = problems.filter { !known.contains($0.code) }
        known = Set(problems.map(\.code))
        return new
    }
}
