using Fernback.Core.Agent;
using Fernback.Core.Models;
using Fernback.Testing;
using static Fernback.Core.Tests.Setup;

namespace Fernback.Core.Tests;

[TestClass]
public class RealAgentTests
{
    public TestContext TestContext { get; set; } = null!;

    [TestMethod]
    public async Task Sets_up_backs_up_browses_and_restores()
    {
        if (RealAgent.Executable is null) Assert.Inconclusive("Set FERNBACK_AGENT and FERNBACK_RESTIC to test with the real agent.");
        using var stop = CancellationTokenSource.CreateLinkedTokenSource(TestContext.CancellationToken);
        using var agent = new RealAgent();
        var files = Directory.CreateDirectory(Path.Combine(agent.Folder, "files")).FullName;
        var notes = Path.Combine(files, "notes.txt");
        await File.WriteAllTextAsync(notes, "one", stop.Token);

        var session = NewSession(new PipeAgent(agent.PipeName));
        _ = session.RunAsync(stop.Token);
        await WaitAsync(() => session.State == AgentState.Running);
        Assert.IsFalse(session.Status!.IsSetUp);
        var early = await Assert.ThrowsExactlyAsync<AgentException>(() => session.Agent.SnapshotsAsync(stop.Token));
        Assert.AreEqual(AgentException.NotSetUp, early.Code);

        await session.Agent.SetUpAsync(Path.Combine(agent.Folder, "drive"), [files], "correct horse", cancel: stop.Token);
        using var browse = new BrowseModel(session);
        await browse.LoadAsync(); // Right after setup, the agent may still be making its timeline.
        Assert.IsFalse(browse.Loader.HasError, browse.Loader.Error);
        await WaitAsync(() => session.Status is { Phase: Phase.Idle, LastBackup: not null });
        Assert.IsTrue(StatusSummary.IsProtected(session.Status!, session.Now));

        await File.WriteAllTextAsync(notes, "second", stop.Token);
        await File.WriteAllTextAsync(Path.Combine(files, "Desktop.ini"), "", stop.Token);
        var folder = Directory.CreateDirectory(Path.Combine(files, "folder")).FullName;
        await File.WriteAllTextAsync(Path.Combine(folder, "inside.txt"), "inside", stop.Token);
        await session.BackUpAsync();
        await WaitAsync(() => browse.Snapshots.Count == 2 && session.Status is { Phase: Phase.Idle });
        var item = browse.Entries.Single(entry => entry.Name == "notes.txt");
        await browse.FollowAsync(item);
        Assert.HasCount(2, browse.Changes);

        var found = await session.Agent.SearchAsync("NOTES", 10, stop.Token);
        Assert.IsTrue(found.Single().IsCurrent);
        using var digest = new Digest(session);
        await WaitAsync(() => digest.Recent.Count > 0);
        Assert.AreEqual("inside.txt, notes.txt", string.Join(", ", digest.Recent.Select(recent => recent.Name).Order())); // Not Desktop.ini.
        Assert.AreEqual(new FolderSize(3, 12), digest.Folders.Single().Size);
        var versions = await session.Agent.HistoryAsync(item.Entry.Path, stop.Token);
        var target = Directory.CreateDirectory(Path.Combine(agent.Folder, "restored")).FullName;
        var first = await session.Agent.RestoreAsync(item.Entry.Path, versions[1].Snapshot, target, stop.Token);
        var second = await session.Agent.RestoreAsync(item.Entry.Path, versions[0].Snapshot, target, stop.Token);
        Assert.AreEqual("one", await File.ReadAllTextAsync(first, stop.Token));
        Assert.AreEqual("second", await File.ReadAllTextAsync(second, stop.Token));

        // Several at once, from the app's side.
        var both = browse.Entries.Where(entry => entry.Name is "notes.txt" or "folder").ToArray();
        await session.RestoreAsync(both, target);
        var notice = session.Notices[^1];
        Assert.AreEqual("Restored 2 items", notice.Title, notice.Message);
        Assert.AreEqual("inside", await File.ReadAllTextAsync(Path.Combine(notice.Paths[0], "inside.txt"), stop.Token));

        // Back to where it was, beside the file that's there now.
        await File.WriteAllTextAsync(notes, "newer", stop.Token);
        await session.RestoreAsync([item]);
        Assert.AreEqual("newer", await File.ReadAllTextAsync(notes, stop.Token));
        var copy = session.Notices[^1].Paths.Single();
        Assert.Contains(Path.GetFileName(copy), Directory.GetFiles(files).Select(file => Path.GetFileName(file)));
        Assert.AreEqual("second", await File.ReadAllTextAsync(copy, stop.Token));

        var inside = (await session.Agent.SearchAsync("inside", 1, stop.Token)).Single();
        Directory.Delete(folder, recursive: true);
        await session.RestoreAsync([new(inside, inside.Snapshot, session.Now)]);
        Assert.Contains("no longer exists", session.Notices[^1].Message);
        Assert.IsFalse(Directory.Exists(folder));
        await stop.CancelAsync();
    }

    private static async Task WaitAsync(Func<bool> condition)
    {
        for (var i = 0; i < 1200 && !condition(); i++) await Task.Delay(50);
        Assert.IsTrue(condition(), "The agent took too long.");
    }
}
