using System.Runtime.CompilerServices;
using System.Threading.Channels;
using Fernback.Core.Agent;
using Fernback.Core.Models;

namespace Fernback.Core.Demo;

public enum DemoScene { Healthy, Working, Problem, Setup, Offline }

/// <summary>A pretend agent with sample data. It never touches a real file.</summary>
public sealed class DemoAgent : IAgent
{
    private const long Hour = 60 * 60;
    private const long GB = 1024L * 1024 * 1024;

    private readonly TimeProvider _time;
    private readonly DemoScene _scene;
    private readonly TimeSpan _workTime;
    private readonly DemoCatalog _catalog;
    private readonly List<Channel<AgentStatus>> _watchers = [];
    private readonly Lock _lock = new();
    private AgentStatus _status;

    public DemoAgent(DemoScene scene, TimeProvider time, TimeSpan? workTime = null)
    {
        (_scene, _time, _workTime) = (scene, time, workTime ?? TimeSpan.FromSeconds(4));
        var now = Now;
        var latest = scene == DemoScene.Problem ? now - 98 * Hour : now - 22 * 60;
        _catalog = new DemoCatalog(scene == DemoScene.Setup ? [] : DemoFiles.Snapshots(latest), latest);
        _status = scene == DemoScene.Setup ? new AgentStatus { ApiVersion = 1 } : SampleStatus(latest);
    }

    public bool IsDemo => true;

    private long Now => _time.GetUtcNow().ToUnixTimeSeconds();

    public async IAsyncEnumerable<AgentStatus> WatchAsync([EnumeratorCancellation] CancellationToken cancel = default)
    {
        if (_scene == DemoScene.Offline) throw new AgentUnavailableException();
        var watcher = Channel.CreateUnbounded<AgentStatus>();
        lock (_lock)
        {
            watcher.Writer.TryWrite(_status);
            _watchers.Add(watcher);
        }
        try
        {
            await foreach (var status in watcher.Reader.ReadAllAsync(cancel).ConfigureAwait(false)) yield return status;
        }
        finally
        {
            lock (_lock) _watchers.Remove(watcher);
        }
    }

    public Task SetUpAsync(string repo, IReadOnlyList<string> sources, string password, bool useExisting = false, CancellationToken cancel = default)
    {
        if (repo == DemoPlaces.UsedRepo && !useExisting) throw new AgentException("There is already a backup in this folder.", AgentException.AlreadyExists);
        Update(_ => SampleStatus(Now) with { Repo = repo, Sources = sources, LastBackup = null, LastProof = null, ProvenFiles = null, LastCleanup = null });
        return BackUpAsync(cancel);
    }

    public Task SaveSettingsAsync(IReadOnlyList<string> sources, IReadOnlyList<string> excludes, CancellationToken cancel = default)
    {
        Update(status => status with { Sources = sources, Excludes = excludes });
        return Task.CompletedTask;
    }

    // Without the drive, the agent remembers the request.
    public Task BackUpAsync(CancellationToken cancel = default) => _status is { IsSetUp: true, IsConnected: false } ? Task.CompletedTask : WorkAsync(Phase.BackingUp, status =>
    {
        var now = Now;
        _catalog.Add(DemoFiles.New(now, isFull: false));
        return status with { LastBackup = now, LastAttempt = now, NextBackup = now + Hour };
    });

    public Task TestAsync(CancellationToken cancel = default) =>
        WorkAsync(Phase.Proving, status => status with { LastProof = Now, ProvenFiles = 50 });

    public Task<IReadOnlyList<Snapshot>> SnapshotsAsync(CancellationToken cancel = default) => Read(() => _catalog.Snapshots);

    public Task<IReadOnlyList<Entry>> ListAsync(string path, string? snapshot, CancellationToken cancel = default) => Read(() => _catalog.List(path, snapshot));

    public Task<IReadOnlyList<Entry>> HistoryAsync(string path, CancellationToken cancel = default) => Read(() => _catalog.History(path));

    public Task<IReadOnlyList<Entry>> SearchAsync(string text, int limit, CancellationToken cancel = default) => Read(() => _catalog.Search(text, limit));

    public Task<IReadOnlyList<Entry>> RecentAsync(string path, int limit, CancellationToken cancel = default) => Read(() => _catalog.Recent(path, limit));

    public Task<FolderSize> SizeAsync(string path, CancellationToken cancel = default) => Read(() => _catalog.Size(path));

    public async Task<string> RestoreAsync(string path, string? snapshot, string target, CancellationToken cancel = default)
    {
        var entry = await Read(() => _catalog.Get(path, snapshot)).ConfigureAwait(false) ?? throw new AgentException("That file isn't in this backup.");
        await Task.Delay(_workTime / 4, _time, cancel).ConfigureAwait(false);
        return $@"{target.TrimEnd('\\')}\{entry.Name}";
    }

    private Task<T> Read<T>(Func<T> read)
    {
        if (_scene == DemoScene.Offline) throw new AgentUnavailableException();
        lock (_lock) return Task.FromResult(read());
    }

    private Task WorkAsync(Phase phase, Func<AgentStatus, AgentStatus> finish)
    {
        lock (_lock)
        {
            if (!_status.IsSetUp) throw new AgentException("Fernback isn't set up yet.", AgentException.NotSetUp);
            if (!_status.IsConnected) throw new AgentException("The backup drive isn't connected.");
            if (StatusSummary.IsWorking(_status.Phase)) throw new AgentException("Fernback is already busy.", AgentException.Busy);
        }
        Update(status => status with { Phase = phase, NextBackup = null });
        _ = FinishAsync();
        return Task.CompletedTask;

        async Task FinishAsync()
        {
            const int steps = 8;
            for (var step = 0; step <= steps; step++)
            {
                if (phase == Phase.BackingUp) Update(status => status with { Progress = SampleProgress((double)step / steps) });
                await Task.Delay(_workTime / (steps + 1), _time).ConfigureAwait(false);
            }
            Update(status => finish(status with { Phase = Phase.Idle, Progress = null, NextBackup = Now + Hour }));
        }
    }

    private void Update(Func<AgentStatus, AgentStatus> change)
    {
        lock (_lock)
        {
            _status = change(_status);
            foreach (var watcher in _watchers) watcher.Writer.TryWrite(_status);
        }
    }

    private AgentStatus SampleStatus(long latest)
    {
        var healthy = new AgentStatus
        {
            ApiVersion = 1,
            IsSetUp = true,
            Phase = Phase.Idle,
            Repo = @"E:\Fernback",
            IsConnected = true,
            DriveFree = 1_212 * GB,
            DriveTotal = 1_863 * GB,
            Sources = DemoFiles.Sources,
            Excludes = ["node_modules", "Thumbs.db"],
            LastBackup = latest,
            NextBackup = latest + Hour,
            LastAttempt = latest,
            LastProof = latest - 5 * Hour,
            ProvenFiles = 50,
            LastCleanup = latest - 9 * Hour,
        };
        if (_scene == DemoScene.Working) return healthy with { Phase = Phase.BackingUp, NextBackup = null, Progress = new(18_400, 12_400_000_000, 90_000, 61_000_000_000, 1_860) };
        return _scene != DemoScene.Problem ? healthy : healthy with
        {
            Phase = Phase.WaitingForDrive,
            IsConnected = false,
            DriveFree = null,
            DriveTotal = null,
            NextBackup = null,
            Unreadable = ["/C/Users/Ana/Documents/Mail archive.pst: is open in another app"],
            Problems = [new(Problem.NoRecentBackup, "No backup for 4 days"), new(Problem.Unreadable, "1 file or folder can't be read, so it isn't backed up")],
        };
    }

    private static BackupProgress SampleProgress(double done)
    {
        const long files = 90_000, bytes = 61_000_000_000;
        return done == 0 ? new(1_200, 48_000_000, null, null, null) // Still counting.
            : new((long)(files * done), (long)(bytes * done), files, bytes, (long)(2_300 * (1 - done)));
    }
}
