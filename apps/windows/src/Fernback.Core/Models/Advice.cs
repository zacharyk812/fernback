using Fernback.Core.Agent;

namespace Fernback.Core.Models;

public enum AdviceAction { None, BackUp, Test, EditSettings, SetClock }

/// <summary>Something the user can do about their backup.</summary>
public sealed record Advice(string Title, string Message, AdviceAction Action, string ActionText)
{
    /// <summary>False while the agent can't do it, such as during a backup.</summary>
    public bool CanAct { get; init; } = true;

    public bool HasAction => Action != AdviceAction.None;

    public static IReadOnlyList<Advice> For(AgentStatus status)
    {
        var all = new List<Advice>();
        var codes = status.Problems.Select(problem => problem.Code).ToHashSet();
        if (!status.IsConnected)
            all.Add(new("Connect your backup drive", $"Fernback can't find {status.Repo}. Backups continue by themselves once the drive is back.", AdviceAction.None, ""));
        else if (status.Error is { Length: > 0 } error)
            all.Add(new("The last backup didn't finish", error, AdviceAction.BackUp, "Try again"));
        else if (codes.Contains(Problem.NoRecentBackup) || codes.Contains(Problem.BackupsFailing))
            all.Add(new("Make a backup now", "Your newest files aren't in your backup yet.", AdviceAction.BackUp, "Back up now"));

        foreach (var (code, message) in status.Problems)
        {
            if (code == Problem.RestoreTestFailed)
                all.Add(new("Some files didn't pass their restore test", "Fernback won't delete any old backups until they pass. Test again, and check your backup drive for errors if this keeps happening.", AdviceAction.Test, "Test again"));
            else if (code == Problem.RestoreTestOverdue)
                all.Add(new("Your backup hasn't been tested lately", "A test restores a few files and checks them, so you know your backup works.", AdviceAction.Test, "Test now"));
            else if (code == Problem.Unreadable)
                all.Add(new("Some files aren't being backed up", "See the details below for each reason. If you don't need them, skip them.", AdviceAction.EditSettings, "Choose what to skip"));
            else if (code == Problem.ClockWrong)
                all.Add(new("Check your PC's clock", "With the wrong date or time, Fernback can't tell when a backup is due.", AdviceAction.SetClock, "Open date & time settings"));
            else if (code is not (Problem.NoRecentBackup or Problem.BackupsFailing))
                all.Add(new(message, "", AdviceAction.None, "")); // From a newer agent.
        }
        return [.. all.Select(advice => advice with
        {
            CanAct = advice.Action switch
            {
                AdviceAction.BackUp => StatusSummary.CanBackUp(status),
                AdviceAction.Test => StatusSummary.CanTest(status),
                _ => true,
            },
        })];
    }
}
