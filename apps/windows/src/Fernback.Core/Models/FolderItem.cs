using Fernback.Core.Agent;

namespace Fernback.Core.Models;

/// <summary>A folder that's being backed up. The size is missing until it's known.</summary>
public sealed record FolderItem(string Path, FolderSize? Size)
{
    public string Name => TimelinePath.Name(Path);
    public string Location => TimelinePath.ToSystem(Path);
    public string Bytes => Size is null ? "" : Format.Size(Size.Bytes);
    public string Detail => Size is null ? Location : $"{Format.Count(Size.Files, "file", "files")}, {Bytes}";

    // Segoe Fluent Icons
    public string Glyph => Name.ToUpperInvariant() switch
    {
        "DESKTOP" => "\uE7F4",
        "DOCUMENTS" => "\uE8A5",
        "DOWNLOADS" => "\uE896",
        "MUSIC" => "\uE8D6",
        "PICTURES" => "\uE8B9",
        "VIDEOS" => "\uE714",
        _ => "\uE8B7",
    };

    public override string ToString() => $"{Name}, {Detail}";
}
