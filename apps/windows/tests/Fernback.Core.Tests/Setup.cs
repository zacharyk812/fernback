using System.Globalization;
using Fernback.Core.Agent;
using Fernback.Core.Demo;
using Fernback.Core.Models;

[assembly: Parallelize(Scope = ExecutionScope.MethodLevel)]

namespace Fernback.Core.Tests;

[TestClass]
public static class Setup
{
    /// <summary>A fixed Wednesday afternoon, in whatever time zone the tests run.</summary>
    public static DateTimeOffset Now { get; } = new(new DateTime(2026, 12, 30, 15, 30, 0, DateTimeKind.Local));

    public static long At(double hoursAgo) => Now.ToUnixTimeSeconds() - (long)(hoursAgo * 3600);

    [AssemblyInitialize]
    public static void UseUsEnglish(TestContext _) => CultureInfo.DefaultThreadCurrentCulture = CultureInfo.CurrentCulture = CultureInfo.GetCultureInfo("en-US");

    public static AgentStatus Healthy { get; } = new()
    {
        ApiVersion = 1, IsSetUp = true, IsConnected = true, Phase = Phase.Idle, Repo = @"E:\Fernback",
        Sources = [@"C:\Users\Ana"], LastBackup = At(1), NextBackup = At(-0.5),
    };

    public static Session NewSession(IAgent agent, Preferences? preferences = null, Func<string, bool>? folderExists = null) =>
        new(agent, preferences ?? new(null), TimeProvider.System, TimeSpan.FromMilliseconds(20)) { BusyDelay = TimeSpan.FromMilliseconds(20), FolderExists = folderExists ?? Directory.Exists };

    public static async Task<Session> ConnectedAsync(DemoScene scene = DemoScene.Healthy, CancellationToken cancel = default)
    {
        var session = NewSession(new DemoAgent(scene, TimeProvider.System, TimeSpan.FromMilliseconds(40)));
        _ = session.RunAsync(cancel);
        await UntilAsync(() => session.State == AgentState.Running);
        return session;
    }

    public static async Task UntilAsync(Func<bool> condition)
    {
        for (var i = 0; i < 500; i++)
        {
            if (condition()) return;
            await Task.Delay(10);
        }
        Assert.Fail("It never happened.");
    }
}
