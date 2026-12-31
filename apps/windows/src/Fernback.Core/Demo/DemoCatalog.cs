using Fernback.Core.Agent;
using Fernback.Core.Models;

namespace Fernback.Core.Demo;

/// <summary>Answers timeline questions about the made-up files, following docs/api.md.</summary>
internal sealed class DemoCatalog
{
    private readonly List<Snapshot> _snapshots;
    private readonly List<Entry> _versions = [];

    public DemoCatalog(List<Snapshot> snapshots, long start)
    {
        _snapshots = snapshots;
        if (snapshots.Count > 0) Fill(start);
    }

    public IReadOnlyList<Snapshot> Snapshots => [.. _snapshots];

    public void Add(Snapshot snapshot)
    {
        if (_snapshots.Count == 0)
        {
            _snapshots.Add(snapshot);
            Fill(snapshot.Time);
            return;
        }
        var previous = _snapshots[^1].Id;
        _snapshots.Add(snapshot);
        for (var i = 0; i < _versions.Count; i++)
            if (_versions[i].Last!.Id == previous) _versions[i] = _versions[i] with { Last = new(snapshot.Id, snapshot.Time), Snapshot = snapshot.Id };
    }

    public IReadOnlyList<Entry> List(string folder, string? snapshot)
    {
        if (_snapshots.Count == 0) return [];
        var at = Find(snapshot);
        var inside = _versions.Where(entry => TimelinePath.IsInside(entry.Path, folder) && IsIn(entry, at)).ToList();
        var files = inside.Where(entry => TimelinePath.Parent(entry.Path) == folder);
        var folders = inside.Select(entry => ChildFolder(entry.Path, folder)).OfType<string>().Distinct().Select(path => AsFolder(path, at));
        return [.. folders.Concat(files)];
    }

    public IReadOnlyList<Entry> History(string path) => [.. _versions.Where(entry => entry.Path == path).OrderByDescending(entry => entry.First!.Time)];

    public IReadOnlyList<Entry> Search(string text, int limit)
    {
        if (_snapshots.Count == 0) return [];
        var folders = _versions.SelectMany(entry => Ancestors(entry.Path)).Distinct().Select(path => AsFolder(path, _snapshots[^1]));
        var files = _versions.GroupBy(entry => entry.Path).Select(versions => versions.MaxBy(entry => entry.First!.Time)!);
        return [.. folders.Concat(files)
            .Where(entry => entry.Name.Contains(text, StringComparison.CurrentCultureIgnoreCase))
            .OrderByDescending(entry => entry.IsCurrent).ThenByDescending(entry => entry.Modified).Take(limit)];
    }

    public IReadOnlyList<Entry> Recent(string folder, int limit) => [.. CurrentIn(folder).OrderByDescending(entry => entry.Modified).Take(limit)];

    public FolderSize Size(string folder) => new(CurrentIn(folder).Count(), CurrentIn(folder).Sum(entry => entry.Size ?? 0));

    private IEnumerable<Entry> CurrentIn(string folder) => _versions.Where(entry => entry.IsCurrent && TimelinePath.IsInside(entry.Path, folder));

    public Entry? Get(string path, string? snapshot) => _snapshots.Count == 0 ? null :
        _versions.Find(entry => entry.Path == path && IsIn(entry, Find(snapshot)))
        ?? (_versions.Exists(entry => TimelinePath.IsInside(entry.Path, path) && IsIn(entry, Find(snapshot))) ? AsFolder(path, Find(snapshot)) : null);

    private Snapshot Find(string? id) =>
        id is null ? _snapshots[^1] : _snapshots.Find(snapshot => snapshot.Id == id) ?? throw new AgentException("That backup isn't there anymore.");

    private void Fill(long latest)
    {
        foreach (var file in DemoFiles.All) AddVersions(file, latest);
    }

    private static bool IsIn(Entry entry, Snapshot at) => entry.First!.Time <= at.Time && at.Time <= entry.Last!.Time;

    private void AddVersions(DemoFile file, long start)
    {
        for (var i = 0; i < file.Edits.Length; i++)
        {
            var modified = Ago(file.Edits[i].HoursAgo);
            var end = i + 1 < file.Edits.Length ? Ago(file.Edits[i + 1].HoursAgo) : file.DeletedHoursAgo is { } gone ? Ago(gone) : long.MaxValue;
            var seen = _snapshots.FindAll(snapshot => snapshot.Time >= modified && snapshot.Time < end);
            if (seen.Count == 0) continue;
            _versions.Add(new Entry
            {
                Path = file.Path,
                Name = TimelinePath.Name(file.Path),
                Kind = EntryKind.File,
                Size = file.Edits[i].Size,
                Modified = modified,
                First = new(seen[0].Id, seen[0].Time),
                Last = new(seen[^1].Id, seen[^1].Time),
                Snapshot = seen[^1].Id,
                IsCurrent = seen[^1] == _snapshots[^1],
            });
        }

        long Ago(double hours) => start - (long)(hours * 3600);
    }

    private Entry AsFolder(string path, Snapshot at)
    {
        var inside = _versions.FindAll(entry => TimelinePath.IsInside(entry.Path, path));
        var first = inside.MinBy(entry => entry.First!.Time)!;
        var last = inside.MaxBy(entry => entry.Last!.Time)!;
        return new Entry
        {
            Path = path,
            Name = TimelinePath.Name(path),
            Kind = EntryKind.Folder,
            Modified = inside.Where(entry => entry.Modified <= at.Time).Max(entry => entry.Modified),
            First = first.First,
            Last = last.Last,
            Snapshot = last.Snapshot,
            IsCurrent = inside.Exists(entry => entry.IsCurrent),
        };
    }

    private static string? ChildFolder(string path, string folder)
    {
        var rest = path[folder.TrimEnd('/').Length..].TrimStart('/');
        var slash = rest.IndexOf('/', StringComparison.Ordinal);
        return slash < 0 ? null : $"{folder.TrimEnd('/')}/{rest[..slash]}";
    }

    private static IEnumerable<string> Ancestors(string path)
    {
        for (var at = TimelinePath.Parent(path); at.Count(c => c == '/') > 3; at = TimelinePath.Parent(at)) yield return at;
    }
}
