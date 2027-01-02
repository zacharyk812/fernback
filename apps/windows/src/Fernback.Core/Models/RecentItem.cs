using Fernback.Core.Agent;

namespace Fernback.Core.Models;

/// <summary>A file that changed lately.</summary>
public sealed class RecentItem : Observable
{
    private string _changed;

    public RecentItem(Entry entry, DateTimeOffset now) => (Entry, _changed) = (entry, Format.Ago(entry.Modified ?? 0, now));

    public Entry Entry { get; }
    public string Name => Entry.Name;
    public string Location => TimelinePath.ToSystem(TimelinePath.Parent(Entry.Path));
    public string Glyph => EntryItem.GlyphFor(Entry);
    public string Changed { get => _changed; private set => Set(ref _changed, value); }

    public void Refresh(DateTimeOffset now) => Changed = Format.Ago(Entry.Modified ?? 0, now);

    public override string ToString() => $"{Name}, changed {Changed}, {Location}";
}
