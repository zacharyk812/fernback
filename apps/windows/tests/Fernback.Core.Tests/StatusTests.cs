using System.Text.Json;
using Fernback.Core.Agent;
using Fernback.Core.Models;
using static Fernback.Core.Tests.Setup;

namespace Fernback.Core.Tests;

[TestClass]
public class StatusTests
{
    private static StatusSummary Summarize(AgentStatus status) => StatusSummary.Create(AgentState.Running, status, Now);

    [TestMethod]
    [DataRow(1, true)]
    [DataRow(23.9, true)]
    [DataRow(24, false)]
    [DataRow(-48, false)] // The clock was wrong.
    public void Protected_needs_a_backup_from_the_last_day(double hoursAgo, bool expected)
    {
        var status = Healthy with { LastBackup = At(hoursAgo) };
        Assert.AreEqual(expected, StatusSummary.IsProtected(status, Now));
        Assert.AreEqual(expected, Summarize(status).Title.Contains("protected", StringComparison.OrdinalIgnoreCase));
    }

    [TestMethod]
    public void Nothing_else_ever_says_protected()
    {
        foreach (var phase in Enum.GetValues<Phase>())
        {
            AgentStatus[] unsafeOnes =
            [
                Healthy with { Phase = phase, Problems = [new("something_new", "The last few backups failed")] },
                Healthy with { Phase = phase, LastBackup = null },
                Healthy with { Phase = phase, LastBackup = At(30) },
                Healthy with { Phase = phase, IsSetUp = false },
            ];
            foreach (var status in unsafeOnes)
            {
                var summary = Summarize(status);
                Assert.DoesNotContain("protected", summary.Title + summary.Detail, StringComparison.OrdinalIgnoreCase);
                Assert.AreNotEqual(Level.Good, summary.Level);
            }
        }
        foreach (var state in new[] { AgentState.Connecting, AgentState.NotRunning, AgentState.NeedsUpdate })
            Assert.DoesNotContain("protected", StatusSummary.Create(state, Healthy, Now).Title, StringComparison.OrdinalIgnoreCase);
    }

    [TestMethod]
    public void The_summary_is_relative_and_keeps_the_exact_times()
    {
        var summary = Summarize(Healthy);
        Assert.AreEqual("Last backup 1 hour ago\nNext backup in 30 minutes", summary.Detail);
        Assert.AreEqual("Last backup: Today at 2:30 PM\nNext backup: Today at 4:00 PM", summary.Times.Replace('\u202f', ' '));
        var first = Summarize(Healthy with { LastBackup = null, Phase = Phase.BackingUp, Progress = new(18_400, 12_400_000_000, 90_000, 61_000_000_000, 1_860) });
        Assert.AreEqual("Making your first backup", first.Title);
        Assert.AreEqual("You can keep using your PC, and close this window.", first.Detail);
        Assert.AreEqual("Backing up, 20%…", first.Tip);
    }

    [TestMethod]
    [DataRow(Phase.Idle, 50L, 100L, null, null, null)]
    [DataRow(Phase.BackingUp, 50L, null, null, "1,200 files checked so far", "")]
    [DataRow(Phase.BackingUp, 1_048_576L, 2_097_152L, null, "1 MB of 2 MB", "50%")]
    [DataRow(Phase.BackingUp, 1_048_576L, 2_097_152L, 59L, "1 MB of 2 MB, less than a minute left", "50%")]
    [DataRow(Phase.BackingUp, 2_097_152L, 2_097_152L, null, "2 MB of 2 MB", "99%")]
    public void Progress_says_how_much_is_done(Phase phase, long bytes, long? total, long? left, string? expected, string? percent)
    {
        var progress = ProgressSummary.Create(Healthy with { Phase = phase, Progress = new(1_200, bytes, total is null ? null : 2_000, total, left) });
        Assert.AreEqual(expected, progress?.Text);
        Assert.AreEqual(percent, progress?.Whole);
        Assert.AreEqual("", ProgressSummary.Create(Healthy with { Phase = Phase.BackingUp })!.Text);
    }

    [TestMethod]
    [DataRow(20L, "less than a minute left")]
    [DataRow(60L, "about 1 minute left")]
    [DataRow(290L, "about 5 minutes left")]
    [DataRow(8 * 60L, "about 10 minutes left")]
    [DataRow(1_860L, "about 30 minutes left")]
    [DataRow(90 * 60L, "about 90 minutes left")]
    [DataRow(100 * 60L, "about 2 hours left")]
    public void Time_left_is_rounded(long seconds, string expected) => Assert.AreEqual(expected, ProgressSummary.TimeLeft(seconds));

    [TestMethod]
    public void Problems_change_the_title_and_the_advice()
    {
        var summary = Summarize(Healthy with { Problems = [new(Problem.NoRecentBackup, "No backup for 3 days")], Phase = Phase.WaitingForDrive });
        Assert.AreEqual(Level.Attention, summary.Level);
        Assert.AreEqual("Your backup needs attention", summary.Title);
        Assert.AreEqual("Last backup 1 hour ago\nWaiting for the backup drive", summary.Detail);
    }

    [TestMethod]
    public void Reads_the_status_in_the_docs()
    {
        const string json = """
            {"apiVersion":1,"isSetUp":true,"phase":"waiting_for_drive","repo":"E:\\Fernback","isConnected":false,"driveFree":null,
             "driveTotal":null,"sources":["C:\\Users\\ana"],"excludes":null,"lastBackup":1798660000,"nextBackup":null,"failures":2,
             "error":"Drive is gone","proofFailures":[{"path":"/C/x","error":"was not restored"}],"problems":[{"code":"no_recent_backup","message":"No backup for 3 days"}],"progress":{"files":1200,"bytes":48000000,"totalFiles":null,"totalBytes":null,"secondsLeft":null},"somethingNew":{}}
            """;
        var status = AgentStatus.Parse(JsonDocument.Parse(json).RootElement);
        Assert.AreEqual(Phase.WaitingForDrive, status.Phase);
        Assert.AreEqual("was not restored", status.ProofFailures[0].Error);
        Assert.IsEmpty(status.Excludes);
        Assert.AreEqual(new(Problem.NoRecentBackup, "No backup for 3 days"), status.Problems.Single());
        Assert.IsNull(status.DriveFree);
        Assert.AreEqual(new(1_200, 48_000_000, null, null, null), status.Progress);
    }

    [TestMethod]
    [DataRow("""{"apiVersion":1,"isSetUp":false,"phase":"idle","isConnected":null,"failures":null}""", 1, false)]
    [DataRow("""{"apiVersion":2,"isSetUp":true,"phase":7,"sources":"changed"}""", 2, true)]
    public void Ignores_fields_that_mean_nothing(string json, int version, bool isSetUp)
    {
        var status = AgentStatus.Parse(JsonDocument.Parse(json).RootElement);
        Assert.AreEqual(version, status.ApiVersion);
        Assert.AreEqual(isSetUp, status.IsSetUp);
    }

    [TestMethod]
    public void Unknown_phases_are_not_an_error() => Assert.AreEqual(Phase.Unknown, JsonSerializer.Deserialize<Phase>("\"polishing\""));

    [TestMethod]
    [DataRow(Problem.NoRecentBackup, AdviceAction.BackUp)]
    [DataRow(Problem.BackupsFailing, AdviceAction.BackUp)]
    [DataRow(Problem.RestoreTestFailed, AdviceAction.Test)]
    [DataRow(Problem.RestoreTestOverdue, AdviceAction.Test)]
    [DataRow(Problem.Unreadable, AdviceAction.EditSettings)]
    [DataRow(Problem.ClockWrong, AdviceAction.SetClock)]
    public void Advice_goes_by_the_code(string code, AdviceAction expected) =>
        Assert.AreEqual(expected, Advice.For(Healthy with { Problems = [new(code, "Any wording")] }).Single().Action);

    [TestMethod]
    public void Advice_fits_the_drive_and_the_last_error()
    {
        Assert.IsEmpty(Advice.For(Healthy));
        Assert.AreEqual("Something new", Advice.For(Healthy with { Problems = [new("something_new", "Something new")] }).Single().Title);
        Problem[] stale = [new(Problem.NoRecentBackup, "No backup for 3 days")];
        Assert.AreEqual("Connect your backup drive", Advice.For(Healthy with { IsConnected = false, Error = "x", Problems = stale }).Single().Title);
        Assert.AreEqual("Try again", Advice.For(Healthy with { Error = "x", Problems = stale }).Single().ActionText);
    }

    [TestMethod]
    public void Only_new_problems_are_reported()
    {
        static Problem[] Stale(int days) => [new(Problem.NoRecentBackup, $"No backup for {days} days")];
        var failing = new Problem(Problem.BackupsFailing, "The last few backups failed");
        var tracker = new ProblemTracker([]);
        Assert.HasCount(1, tracker.Update(Stale(3)));
        Assert.IsEmpty(tracker.Update(Stale(3)));
        Assert.IsEmpty(tracker.Update(Stale(4)));
        Assert.AreEqual(failing, tracker.Update([.. Stale(4), failing]).Single());
        tracker.Update([]);
        Assert.HasCount(1, tracker.Update(Stale(3)));
        Assert.IsEmpty(new ProblemTracker(tracker.Seen).Update(Stale(5)));
    }

    [TestMethod]
    [DataRow(Phase.Idle, true)]
    [DataRow(Phase.WaitingToRetry, true)]
    [DataRow(Phase.WaitingForPower, true)]
    [DataRow(Phase.WaitingForDrive, false)]
    [DataRow(Phase.BackingUp, false)]
    [DataRow(Phase.Proving, false)]
    [DataRow(Phase.CleaningUp, false)]
    public void Backing_up_is_offered_unless_it_is_working_or_waiting_for_the_drive(Phase phase, bool expected)
    {
        var status = Healthy with { Phase = phase, Problems = [new(Problem.BackupsFailing, "")] };
        Assert.AreEqual(expected, StatusSummary.CanBackUp(status));
        Assert.AreEqual(expected, Advice.For(status).Single().CanAct);
    }
}
