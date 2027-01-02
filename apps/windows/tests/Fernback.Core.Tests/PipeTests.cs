using System.Diagnostics;
using Fernback.Core.Agent;
using Fernback.Core.Demo;
using Fernback.Core.Models;
using Fernback.Testing;
using static Fernback.Core.Tests.Setup;

namespace Fernback.Core.Tests;

[TestClass]
public class PipeTests
{
    private readonly string _name = $"fernback-test-{Guid.NewGuid():N}"[..24];

    public TestContext TestContext { get; set; } = null!;

    private static DemoAgent Demo(DemoScene scene = DemoScene.Healthy) => new(scene, TimeProvider.System, TimeSpan.FromMilliseconds(40));

    [TestMethod]
    public void The_pipe_is_named_after_the_user() => Assert.AreEqual("fernback-S-1-5-21-7", PipeAgent.PipeName("S-1-5-21-7"));

    [TestMethod]
    public async Task Every_method_works_over_a_real_pipe()
    {
        await using var server = new FakeAgentServer(Demo(), _name);
        var agent = new PipeAgent(_name);

        var snapshots = await agent.SnapshotsAsync(TestContext.CancellationToken);
        Assert.HasCount(90, snapshots);
        var entries = await agent.ListAsync("/C/Users/Ana/Documents", null, TestContext.CancellationToken);
        Assert.Contains("Budget.xlsx", entries.Select(entry => entry.Name));
        var versions = await agent.HistoryAsync("/C/Users/Ana/Documents/Budget.xlsx", TestContext.CancellationToken);
        Assert.IsGreaterThan(2, versions.Count);
        Assert.HasCount(1, await agent.SearchAsync("budget", 1, TestContext.CancellationToken));
        Assert.AreEqual(@"D:\Out\Budget.xlsx", await agent.RestoreAsync(versions[1].Path, versions[1].Snapshot, @"D:\Out", TestContext.CancellationToken));
        await agent.SaveSettingsAsync([@"C:\Users\Ana"], [], TestContext.CancellationToken);
        await agent.TestAsync(TestContext.CancellationToken);
        var busy = await Assert.ThrowsExactlyAsync<AgentException>(() => agent.BackUpAsync(TestContext.CancellationToken));
        Assert.AreEqual(AgentException.Busy, busy.Code);
    }

    [TestMethod]
    public async Task Setup_sends_ordinary_paths_and_unicode()
    {
        await using var server = new FakeAgentServer(Demo(DemoScene.Setup), _name);
        await new PipeAgent(_name).SetUpAsync(@"E:\Fernback", [@"C:\Users\Zoë"], "fougère 🌿", cancel: TestContext.CancellationToken);
        var sent = System.Text.Json.JsonDocument.Parse(server.Requests.Single()).RootElement.GetProperty("params");
        Assert.AreEqual(@"C:\Users\Zoë", sent.GetProperty("sources")[0].GetString());
        Assert.AreEqual("fougère 🌿", sent.GetProperty("password").GetString());
    }

    [TestMethod]
    public async Task Progress_reloads_nothing()
    {
        await using var server = new FakeAgentServer(new DemoAgent(DemoScene.Healthy, TimeProvider.System, TimeSpan.FromMilliseconds(400)), _name);
        var session = NewSession(new PipeAgent(_name));
        using var browse = new BrowseModel(session);
        using var digest = new Digest(session);
        using var overview = new OverviewModel(session, browse, digest);
        _ = session.RunAsync(TestContext.CancellationToken);
        await UntilAsync(() => browse is { HasSnapshots: true, Loader.IsLoading: false } && digest.Recent.Count > 0);

        var seen = new List<(double Percent, int Requests, object Entries, object Folders, object Recent, object Moments)>();
        overview.PropertyChanged += (_, _) =>
        {
            if (overview.Progress is { Percent: { } percent }) seen.Add((percent, server.Requests.Count, browse.Entries, overview.Folders, overview.Recent, overview.GoBackTo));
        };
        await session.BackUpAsync();
        await UntilAsync(() => browse.Snapshots.Count == 91);
        Assert.IsGreaterThan(5, seen.Count);
        Assert.AreEqual(100, seen[^1].Percent);
        Assert.HasCount(1, seen.Select(at => at with { Percent = 0 }).Distinct());
    }

    [TestMethod]
    public async Task Watching_follows_a_backup()
    {
        var agent = Demo();
        await using var server = new FakeAgentServer(agent, _name);
        var phases = new List<Phase>();
        await foreach (var status in new PipeAgent(_name).WatchAsync(TestContext.CancellationToken))
        {
            if (phases.LastOrDefault() != status.Phase) phases.Add(status.Phase);
            if (phases.Count == 1) await agent.BackUpAsync(TestContext.CancellationToken);
            if (phases.Count == 3) break;
        }
        Phase[] expected = [Phase.Idle, Phase.BackingUp, Phase.Idle];
        CollectionAssert.AreEqual(expected, phases);
    }

    [TestMethod]
    public async Task A_quiet_agent_is_asked_again_and_a_hung_one_is_dropped()
    {
        await using var server = new FakeAgentServer(Demo(), _name);
        var agent = new PipeAgent(_name) { CheckInterval = TimeSpan.FromMilliseconds(30), ReplyTimeout = TimeSpan.FromMilliseconds(500) };
        var count = 0;
        await Assert.ThrowsExactlyAsync<AgentUnavailableException>(async () =>
        {
            await foreach (var _ in agent.WatchAsync(TestContext.CancellationToken))
                if (++count == 3) server.RawReplies["status"] = "";
        });
        Assert.IsGreaterThanOrEqualTo(3, count);
    }

    [TestMethod]
    public async Task A_missing_agent_is_noticed_quickly()
    {
        var clock = Stopwatch.StartNew();
        await Assert.ThrowsExactlyAsync<AgentUnavailableException>(() => new PipeAgent(_name).SnapshotsAsync(TestContext.CancellationToken));
        Assert.IsLessThan(5, clock.Elapsed.TotalSeconds);
    }

    [TestMethod]
    [DataRow("not json")]
    [DataRow("[]")]
    [DataRow("""{"jsonrpc":"2.0","id":1}""")]
    [DataRow("""{"jsonrpc":"2.0","id":1,"result":{"no":"list"}}""")]
    [DataRow("""{"jsonrpc":"2.0","id":1,"error":{"code":"odd"}}""")]
    public async Task Nonsense_becomes_a_clear_error(string reply)
    {
        await using var server = new FakeAgentServer(Demo(), _name) { RawReplies = { ["snapshots"] = reply } };
        var error = await Assert.ThrowsExactlyAsync<AgentException>(() => new PipeAgent(_name).SnapshotsAsync(TestContext.CancellationToken));
        Assert.Contains("doesn't understand", error.Message);
    }

    [TestMethod]
    public async Task A_slow_reply_times_out()
    {
        await using var server = new FakeAgentServer(Demo(), _name) { RawReplies = { ["search"] = "" } };
        var agent = new PipeAgent(_name) { ReplyTimeout = TimeSpan.FromMilliseconds(100) };
        await Assert.ThrowsExactlyAsync<AgentException>(() => agent.SearchAsync("x", 5, TestContext.CancellationToken));
    }

    [TestMethod]
    public async Task A_timeline_that_is_not_ready_is_waited_for()
    {
        const string busy = """{"jsonrpc":"2.0","id":1,"error":{"code":-32001,"message":"the timeline isn't ready"}}""";
        await using var server = new FakeAgentServer(Demo(), _name) { RawReplies = { ["snapshots"] = busy, ["restore"] = busy } };
        var session = NewSession(new PipeAgent(_name), folderExists: _ => true);
        using var browse = new BrowseModel(session);

        var loading = browse.LoadAsync();
        await UntilAsync(() => browse.Loader.IsPreparing);
        Assert.IsFalse(browse.Loader.HasError);
        Assert.IsFalse(browse.IsEmpty);
        server.RawReplies.Remove("snapshots");
        await loading;
        Assert.IsFalse(browse.Loader.IsPreparing);
        Assert.HasCount(90, browse.Snapshots);

        var entry = (await session.Agent.SearchAsync("budget", 1, TestContext.CancellationToken))[0];
        var restoring = session.RestoreAsync([new(entry, entry.Snapshot, session.Now)], @"D:\Out");
        await UntilAsync(() => session.Notices is [{ IsRunning: true, Message.Length: > 0 }]);
        server.RawReplies.Remove("restore");
        await restoring;
        Assert.AreEqual(NoticeKind.Success, session.Notices[0].Kind);
    }

    [TestMethod]
    public async Task What_the_digest_cannot_load_is_left_out()
    {
        const string unknown = """{"jsonrpc":"2.0","id":1,"error":{"code":-32601,"message":"Method not found"}}""";
        await using var server = new FakeAgentServer(Demo(), _name) { RawReplies = { ["recent"] = unknown } };
        var session = NewSession(new PipeAgent(_name));
        using var digest = new Digest(session);
        _ = session.RunAsync(TestContext.CancellationToken);
        await UntilAsync(() => digest.Folders is [{ Size.Files: 2 }, ..]);
        Assert.IsEmpty(digest.Recent);
        Assert.IsEmpty(session.Notices);
    }

    [TestMethod]
    public async Task Restoring_several_stops_at_the_first_error()
    {
        await using var server = new FakeAgentServer(Demo(), _name);
        var session = NewSession(new PipeAgent(_name), folderExists: folder => folder != @"C:\Gone");
        var found = await session.Agent.SearchAsync("chapter", 10, TestContext.CancellationToken);
        EntryItem[] items = [.. found.Select(entry => new EntryItem(entry, entry.Snapshot, session.Now))];
        var lost = new EntryItem(found[0] with { Path = "/C/Gone/a.txt", Name = "a.txt" }, null, session.Now);

        await session.RestoreAsync(items, @"D:\Out");
        Assert.AreEqual($"Restored {items.Length} items", session.Notices[0].Title);
        Assert.HasCount(items.Length, session.Notices[0].Paths);

        await session.RestoreAsync([items[0], lost, items[1]]);
        var notice = session.Notices[1];
        Assert.AreEqual(NoticeKind.Error, notice.Kind);
        Assert.AreEqual("Couldn't restore a.txt", notice.Title);
        Assert.StartsWith(@"The folder C:\Gone no longer exists. Use Restore to choose another place.", notice.Message);
        Assert.AreEqual($@"{items[0].Location}\{items[0].Name}", notice.Paths.Single());
        Assert.Contains(notice.Paths[0], notice.Message);

        await session.RestoreAsync([lost, items[0]]);
        Assert.EndsWith("Nothing was restored.", session.Notices[2].Message);
        Assert.IsFalse(session.Notices[2].HasPaths);
    }

    [TestMethod]
    public async Task A_busy_agent_is_not_called_stopped()
    {
        const string busy = """{"jsonrpc":"2.0","id":1,"error":{"code":-32001,"message":"the timeline isn't ready"}}""";
        await using var server = new FakeAgentServer(Demo(), _name) { RawReplies = { ["subscribe"] = busy } };
        var session = NewSession(new PipeAgent(_name));
        var states = new List<AgentState>();
        session.Changed += () => states.Add(session.State);
        _ = session.RunAsync(TestContext.CancellationToken);
        await UntilAsync(() => server.Requests.Count >= 3);
        server.RawReplies.Remove("subscribe");
        await UntilAsync(() => session.State == AgentState.Running);
        Assert.DoesNotContain(AgentState.NotRunning, states);
    }

    [TestMethod]
    public async Task A_closed_connection_is_opened_again_without_saying_the_agent_stopped()
    {
        await using var server = new FakeAgentServer(Demo(), _name);
        var session = NewSession(new PipeAgent(_name));
        var states = new List<AgentState>();
        session.Changed += () => states.Add(session.State);
        _ = session.RunAsync(TestContext.CancellationToken);
        await UntilAsync(() => states.Count == 1);
        server.DropConnections();
        await UntilAsync(() => states.Count == 3);
        AgentState[] expected = [AgentState.Running, AgentState.Connecting, AgentState.Running];
        CollectionAssert.AreEqual(expected, states);
    }

    [TestMethod]
    public async Task Status_is_dropped_when_the_agent_stops_and_returns_when_it_does()
    {
        using var stop = CancellationTokenSource.CreateLinkedTokenSource(TestContext.CancellationToken);
        var session = NewSession(new PipeAgent(_name));
        var server = new FakeAgentServer(Demo(), _name);
        _ = session.RunAsync(stop.Token);
        await UntilAsync(() => session.State == AgentState.Running);

        await server.DisposeAsync();
        await UntilAsync(() => session.State == AgentState.NotRunning);
        Assert.IsNull(session.Status);

        await using var back = new FakeAgentServer(Demo(), _name);
        await UntilAsync(() => session.State == AgentState.Running);
        await stop.CancelAsync();
    }
}
