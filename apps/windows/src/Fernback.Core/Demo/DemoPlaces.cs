using Fernback.Core.Models;

namespace Fernback.Core.Demo;

public sealed class DemoPlaces : IPlaces
{
    /// <summary>Pretends to hold a backup from another computer.</summary>
    public const string UsedRepo = @"F:\Fernback";

    private const long GB = 1024L * 1024 * 1024;

    public IReadOnlyList<DriveChoice> Drives() =>
    [
        new(@"E:\", "Backup Plus", 1_212 * GB, 1_863 * GB, IsRemovable: false),
        new(@"F:\", "USB Drive", 97 * GB, 115 * GB, IsRemovable: true),
    ];

    public IReadOnlyList<string> Folders() => DemoFiles.Sources;
}
