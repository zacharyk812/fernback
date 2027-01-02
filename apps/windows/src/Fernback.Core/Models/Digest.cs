using Fernback.Core.Agent;

namespace Fernback.Core.Models;

/// <summary>What's in the latest backup, at a glance. It's extra, so what can't be loaded is left out without an error.</summary>
public sealed class Digest : Observable, IDisposable
{
    private const int RecentLimit = 7;

    private readonly Session _session;
    private readonly Loader _loader;
    private (long? Backup, long? Cleanup) _loaded;

    public Digest(Session session)
    {
        _session = session;
        _loader = new Loader(session.BusyDelay);
        _session.Changed += OnSessionChanged;
        OnSessionChanged();
    }

    /// <summary>The folders being backed up.</summary>
    public IReadOnlyList<FolderItem> Folders { get; private set; } = [];
    public IReadOnlyList<RecentItem> Recent { get; private set; } = [];

    public Task LoadAsync()
    {
        _loaded = (_session.Status?.LastBackup, _session.Status?.LastCleanup);
        string[] paths = [.. Folders.Select(folder => folder.Path)];
        return _loader.RunAsync(async cancel =>
        {
            var recent = new List<Entry>();
            var folders = new List<FolderItem>();
            foreach (var path in paths)
            {
                recent.AddRange(await TryAsync(() => _session.Agent.RecentAsync(path, RecentLimit, cancel)) ?? []);
                var size = await TryAsync(() => _session.Agent.SizeAsync(path, cancel));
                folders.Add(new(path, size is { Files: > 0 } ? size : null));
            }
            cancel.ThrowIfCancellationRequested();
            if (!folders.SequenceEqual(Folders)) Folders = folders;
            Recent = [.. recent.DistinctBy(entry => entry.Path).OrderByDescending(entry => entry.Modified).Take(RecentLimit).Select(entry => new RecentItem(entry, _session.Now))];
            Raise(null);
        });
    }

    public void Dispose()
    {
        _session.Changed -= OnSessionChanged;
        _loader.Dispose();
    }

    private static async Task<T?> TryAsync<T>(Func<Task<T>> ask) where T : class
    {
        try
        {
            return await ask();
        }
        catch (AgentException error) when (error.Code != AgentException.Busy) // The loader tries again when it's busy.
        {
            return null;
        }
    }

    private void OnSessionChanged()
    {
        if (_session.Status is not { IsSetUp: true } status) return;
        foreach (var item in Recent) item.Refresh(_session.Now);
        string[] paths = [.. status.Sources.Select(TimelinePath.FromSystem)];
        var isSame = paths.SequenceEqual(Folders.Select(folder => folder.Path));
        if (!isSame)
        {
            Folders = [.. paths.Select(path => new FolderItem(path, Folders.FirstOrDefault(folder => folder.Path == path)?.Size))];
            Raise(null);
        }
        if (!isSame || (status.LastBackup, status.LastCleanup) != _loaded) _ = LoadAsync();
    }
}
