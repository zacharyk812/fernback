using Fernback.Core.Agent;

namespace Fernback.Core.Models;

public sealed class VersionItem(Entry entry, bool isNewest, DateTimeOffset now)
{
    public EntryItem Item { get; } = new(entry, entry.Snapshot, now);
    public string Title { get; } = entry.Modified is { } time ? Format.Moment(time, now) : "Unknown date";
    public string Size => Item.Size;
    public string Seen { get; } = entry is { First: { } first, Last: { } last }
        ? first.Id == last.Id
            ? $"In the backup from {Format.MomentInText(first.Time, now)}"
            : $"In backups from {Format.MomentInText(first.Time, now)} to {Format.MomentInText(last.Time, now)}"
        : "";
    public string Badge { get; } = entry.IsCurrent ? "Latest" : isNewest ? "Deleted" : "";
    public bool HasBadge => Badge.Length > 0;
    public string RestoreName => $"Restore the version from {Title}";

    public override string ToString() => string.Join(", ", new[] { $"Changed {Title}", Size, Badge, Seen }.Where(part => part.Length > 0));
}

public sealed class HistoryModel(Session session, EntryItem item) : Observable, IDisposable
{
    public Loader Loader { get; } = new(session.BusyDelay);
    public string Name => item.Name;
    public string Glyph => item.Glyph;
    public string Location => item.Location;
    public IReadOnlyList<VersionItem> Versions { get; private set; } = [];
    public string Count => Loader.IsLoading ? "" : Format.Count(Versions.Count, "version", "versions");

    public async Task LoadAsync()
    {
        await Loader.RunAsync(async cancel =>
        {
            var found = await session.Agent.HistoryAsync(item.Entry.Path, cancel);
            Versions = [.. found.Select((entry, index) => new VersionItem(entry, index == 0, session.Now))];
        });
        Raise(null);
    }

    public void Dispose() => Loader.Dispose();
}
