using Fernback.Core.Agent;

namespace Fernback.Core.Models;

/// <summary>Picks out problems the user hasn't been told about yet.</summary>
public sealed class ProblemTracker(IEnumerable<string> seen)
{
    private HashSet<string> _seen = [.. seen];

    /// <summary>The codes of the problems the user knows about.</summary>
    public IReadOnlyCollection<string> Seen => _seen;

    public IReadOnlyList<Problem> Update(IReadOnlyList<Problem> problems)
    {
        var fresh = problems.Where(problem => !_seen.Contains(problem.Code)).DistinctBy(problem => problem.Code).ToList();
        _seen = [.. problems.Select(problem => problem.Code)]; // A problem that went away and came back is new again.
        return fresh;
    }
}
