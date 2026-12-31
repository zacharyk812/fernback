namespace Fernback.Core.Agent;

public interface IAgent
{
    /// <summary>True if this is sample data and nothing is really backed up or restored.</summary>
    bool IsDemo { get; }

    /// <summary>The status now, then again whenever it changes. Throws once the agent stops answering.</summary>
    IAsyncEnumerable<AgentStatus> WatchAsync(CancellationToken cancel = default);

    /// <summary>With useExisting, carries on with the backup already in the folder.</summary>
    Task SetUpAsync(string repo, IReadOnlyList<string> sources, string password, bool useExisting = false, CancellationToken cancel = default);
    Task SaveSettingsAsync(IReadOnlyList<string> sources, IReadOnlyList<string> excludes, CancellationToken cancel = default);
    Task BackUpAsync(CancellationToken cancel = default);
    Task TestAsync(CancellationToken cancel = default);
    Task<IReadOnlyList<Snapshot>> SnapshotsAsync(CancellationToken cancel = default);
    Task<IReadOnlyList<Entry>> ListAsync(string path, string? snapshot, CancellationToken cancel = default);
    Task<IReadOnlyList<Entry>> HistoryAsync(string path, CancellationToken cancel = default);
    Task<IReadOnlyList<Entry>> SearchAsync(string text, int limit, CancellationToken cancel = default);

    /// <summary>The files below a folder that changed last, newest first.</summary>
    Task<IReadOnlyList<Entry>> RecentAsync(string path, int limit, CancellationToken cancel = default);
    Task<FolderSize> SizeAsync(string path, CancellationToken cancel = default);
    Task<string> RestoreAsync(string path, string? snapshot, string target, CancellationToken cancel = default);
}

/// <summary>The agent refused or failed. The message is written for the user.</summary>
public class AgentException(string message, int code = AgentException.Failed) : Exception(message)
{
    public const int Failed = -32000;
    public const int Busy = -32001;
    public const int NotSetUp = -32002;
    public const int AlreadyExists = -32003;

    public int Code { get; } = code;
}

/// <summary>The agent isn't running, or stopped answering.</summary>
public sealed class AgentUnavailableException() : AgentException("Fernback's background agent isn't running.");
