using Fernback.Core.Agent;

namespace Fernback.Core.Models;

/// <summary>A file or folder as shown in a list.</summary>
public sealed class EntryItem(Entry entry, string? snapshot, DateTimeOffset now, bool showLocation = false, bool isDeleted = false)
{
    public Entry Entry { get; } = entry;

    /// <summary>The snapshot to restore from.</summary>
    public string? Snapshot { get; } = snapshot;

    public string Name => Entry.Name;
    public bool IsFolder => Entry.Kind == EntryKind.Folder;
    public string Size { get; } = entry.Kind is EntryKind.Folder or EntryKind.Link ? "" : Format.Size(entry.Size);
    private string Kind => Entry.Kind switch { EntryKind.Folder => "folder", EntryKind.Link => "link", _ => Size };
    public string Modified { get; } = Format.ColumnDate(entry.Modified);
    public string Location { get; } = TimelinePath.ToSystem(TimelinePath.Parent(entry.Path));
    public string Glyph { get; } = GlyphFor(entry);
    public bool IsDeleted { get; } = isDeleted;
    public string Note { get; } = !isDeleted ? "" : entry.Last is { } last ? $"Deleted. Last seen {Format.MomentInText(last.Time, now)}" : "Deleted";

    /// <summary>The smaller second line.</summary>
    public string Caption => string.Join(" · ", new[] { showLocation ? Location : "", Note }.Where(part => part.Length > 0));

    /// <summary>What Narrator reads for the whole row.</summary>
    public string Description => string.Join(", ", new[] { Name, Kind, Modified.Length > 0 ? $"modified {Modified}" : "", Caption }.Where(part => part.Length > 0));

    public override string ToString() => Description;

    // Segoe Fluent Icons
    internal static string GlyphFor(Entry entry) => entry.Kind switch
    {
        EntryKind.Folder => "\uE8B7",
        EntryKind.Link => "\uE71B",
        _ => Path.GetExtension(entry.Name).ToUpperInvariant() switch
        {
            ".JPG" or ".JPEG" or ".PNG" or ".GIF" or ".HEIC" or ".RAW" or ".BMP" or ".WEBP" => "\uE8B9",
            ".MP4" or ".MOV" or ".MKV" or ".AVI" => "\uE714",
            ".MP3" or ".WAV" or ".FLAC" or ".M4A" => "\uE8D6",
            ".ZIP" or ".7Z" or ".RAR" => "\uF012",
            _ => "\uE8A5",
        },
    };
}
