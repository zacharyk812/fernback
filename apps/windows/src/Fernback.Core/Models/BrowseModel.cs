using Fernback.Core.Agent;

namespace Fernback.Core.Models;

public sealed record Crumb(string Name, string Path)
{
    public override string ToString() => Name;
}

public sealed class BrowseModel : Observable, IDisposable
{
    private static readonly TimeSpan SettleTime = TimeSpan.FromMilliseconds(80);

    private readonly Session _session;
    private readonly Loader _changes;
    private long? _loadedBackup;
    private long? _loadedCleanup;
    private int _index = -1;
    private bool _needsSnapshots = true;
    private EntryItem? _followed;
    private HashSet<string> _changedIn = [];

    public BrowseModel(Session session)
    {
        _session = session;
        Loader = new Loader(session.BusyDelay);
        _changes = new Loader(session.BusyDelay);
        _session.Changed += OnSessionChanged;
    }

    public Loader Loader { get; }
    public string Path { get; private set; } = TimelinePath.Root;
    public IReadOnlyList<Snapshot> Snapshots { get; private set; } = [];
    public IReadOnlyList<EntryItem> Entries { get; private set; } = [];
    public IReadOnlyList<Crumb> Crumbs { get; private set; } = [];

    public Snapshot? Selected => _index >= 0 && _index < Snapshots.Count ? Snapshots[_index] : null;
    public int Index => _index;
    public int LastIndex => Math.Max(0, Snapshots.Count - 1);
    public bool HasSnapshots => Snapshots.Count > 0;
    public bool CanGoOlder => _index > 0;
    public bool CanGoNewer => _index >= 0 && _index < Snapshots.Count - 1;
    /// <summary>The folder above, unless this is one of the folders being backed up.</summary>
    public string? Above => Path == TimelinePath.Root || IsSource(Path) || TimelinePath.Parent(Path) is TimelinePath.Root ? null : TimelinePath.Parent(Path);
    public string Moment => Selected is { } snapshot ? Format.Moment(snapshot.Time, _session.Now) : "No backups yet";
    public string Position => Selected is null ? "" : $"Backup {_index + 1:N0} of {Snapshots.Count:N0}";
    /// <summary>The backups that first had each version of the selected file, by position.</summary>
    public IReadOnlyList<int> Changes { get; private set; } = [];
    public string ChangesText => Changes.Count > 0 ? $"{_followed!.Name} changed" : "";
    public bool IsEmpty => !Loader.IsLoading && !Loader.HasError && Entries.Count == 0;
    public string EmptyText => !HasSnapshots ? "Files show up here after the first backup." : "This folder is empty, or wasn't in this backup.";

    /// <summary>A file to select once its folder is showing.</summary>
    public string? Highlight { get; private set; }

    public Task OpenAsync(string path) => OpenAsync(path, null);

    private Task OpenAsync(string path, string? highlight)
    {
        Highlight = highlight;
        SetPath(path);
        return LoadEntriesAsync(TimeSpan.Zero);
    }

    /// <summary>Shows a file in its folder, in the latest backup.</summary>
    public Task ShowAsync(Entry entry)
    {
        _index = Snapshots.Count - 1;
        return OpenAsync(TimelinePath.Parent(entry.Path), entry.Path);
    }

    /// <summary>Goes to a backup and stays in the same folder.</summary>
    public Task SelectAsync(Snapshot snapshot) => SelectAsync(Nearest(snapshot));

    public Task SelectAsync(int index)
    {
        index = Math.Clamp(index, 0, LastIndex);
        if (index == _index) return Task.CompletedTask;
        _index = index;
        Raise(null);
        return LoadEntriesAsync(SettleTime);
    }

    /// <summary>Goes to the last backup made on a day.</summary>
    public Task SelectDayAsync(DateTime day)
    {
        for (var i = Snapshots.Count - 1; i >= 0; i--)
            if (Format.Local(Snapshots[i].Time).Date <= day.Date) return SelectAsync(i);
        return SelectAsync(0);
    }

    public void Dispose()
    {
        _session.Changed -= OnSessionChanged;
        Loader.Dispose();
        _changes.Dispose();
    }

    /// <summary>Marks the backups where this file changed.</summary>
    public async Task FollowAsync(EntryItem? item)
    {
        if (item is not null) Highlight = null;
        _followed = item is { IsFolder: false } ? item : null;
        _changedIn = [];
        MarkChanges();
        if (_followed is null)
        {
            _changes.Cancel();
            return;
        }
        await _changes.RunAsync(async cancel =>
        {
            var versions = await _session.Agent.HistoryAsync(_followed.Entry.Path, cancel);
            cancel.ThrowIfCancellationRequested();
            _changedIn = [.. versions.Select(version => version.First?.Id).OfType<string>()];
            MarkChanges();
        });
    }

    private void MarkChanges()
    {
        Changes = [.. Enumerable.Range(0, Snapshots.Count).Where(i => _changedIn.Contains(Snapshots[i].Id))];
        Raise(null);
    }

    public async Task LoadAsync()
    {
        (_loadedBackup, _loadedCleanup) = (_session.Status?.LastBackup, _session.Status?.LastCleanup);
        _needsSnapshots = true;
        if (Path == TimelinePath.Root && Sources().FirstOrDefault() is { } first) SetPath(first);
        await Loader.RunAsync(async cancel =>
        {
            var chosen = CanGoNewer ? Selected : null;
            var snapshots = await _session.Agent.SnapshotsAsync(cancel);
            cancel.ThrowIfCancellationRequested();
            (Snapshots, _needsSnapshots) = (snapshots, false);
            _index = chosen is null ? Snapshots.Count - 1 : Nearest(chosen);
            Raise(null);
            await FetchAsync(cancel);
        });
        Raise(nameof(IsEmpty));
        if (_followed is not null) await FollowAsync(_followed);
    }

    private async Task LoadEntriesAsync(TimeSpan delay)
    {
        if (_needsSnapshots)
        {
            await LoadAsync(); // This would cancel a load that is still waiting for them.
            return;
        }
        await Loader.RunAsync(async cancel =>
        {
            await Task.Delay(delay, cancel); // Wait for the timeline to settle while it's being dragged.
            await FetchAsync(cancel);
        });
        Raise(nameof(IsEmpty));
    }

    private async Task FetchAsync(CancellationToken cancel)
    {
        var snapshot = Selected;
        var entries = snapshot is null || Path == TimelinePath.Root ? [] : await _session.Agent.ListAsync(Path, snapshot.Id, cancel);
        // An old version might only have changed since, so look at the latest backup to tell what was deleted.
        var latest = CanGoNewer ? (await _session.Agent.ListAsync(Path, null, cancel)).Select(entry => entry.Path).ToHashSet() : null;
        cancel.ThrowIfCancellationRequested();
        Entries = [.. entries
            .OrderByDescending(entry => entry.Kind == EntryKind.Folder)
            .ThenBy(entry => entry.Name, StringComparer.CurrentCultureIgnoreCase)
            .Select(entry => new EntryItem(entry, entry.Kind == EntryKind.Folder ? snapshot?.Id : entry.Snapshot ?? snapshot?.Id, _session.Now, isDeleted: latest?.Contains(entry.Path) == false))];
        Raise(null);
    }

    private void OnSessionChanged()
    {
        if (_session.Status is not { IsSetUp: true } status) return;
        if ((status.LastBackup, status.LastCleanup) != (_loadedBackup, _loadedCleanup)) _ = LoadAsync();
    }

    private int Nearest(Snapshot chosen)
    {
        for (var i = Snapshots.Count - 1; i >= 0; i--)
            if (Snapshots[i].Time <= chosen.Time) return i;
        return Snapshots.Count > 0 ? 0 : -1;
    }

    private void SetPath(string path)
    {
        Path = path;
        var crumbs = new List<Crumb>();
        for (var at = path; at != TimelinePath.Root; at = TimelinePath.Parent(at))
        {
            crumbs.Insert(0, new(TimelinePath.Name(at), at));
            if (IsSource(at)) break;
        }
        Crumbs = crumbs;
        Entries = [];
        Raise(null);
    }

    private IEnumerable<string> Sources() => (_session.Status?.Sources ?? []).Select(TimelinePath.FromSystem);

    private bool IsSource(string path) => Sources().Contains(path, StringComparer.OrdinalIgnoreCase);
}
