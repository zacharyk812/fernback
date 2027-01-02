namespace Fernback.Core.Models;

/// <summary>A drive that could hold the backup.</summary>
public sealed record DriveChoice(string Root, string Label, long Free, long Total, bool IsRemovable)
{
    public string Name => $"{(Label.Length > 0 ? Label : IsRemovable ? "Removable drive" : "Local disk")} ({Root.TrimEnd('\\')})";
    public string Space => $"{Format.Size(Free)} free of {Format.Size(Total)}";
    public string Repo => Path.EndsInDirectorySeparator(Root) || Root.EndsWith('\\') ? $"{Root}Fernback" : $@"{Root}\Fernback";
    public override string ToString() => $"{Name}, {Space}";
}

public interface IPlaces
{
    IReadOnlyList<DriveChoice> Drives();

    /// <summary>The usual folders to suggest, such as Documents.</summary>
    IReadOnlyList<string> Folders();
}

public sealed class RealPlaces : IPlaces
{
    public IReadOnlyList<DriveChoice> Drives()
    {
        var system = Path.GetPathRoot(Environment.SystemDirectory);
        var all = new List<DriveChoice>();
        foreach (var drive in DriveInfo.GetDrives())
        {
            try
            {
                if (drive.DriveType is not (DriveType.Fixed or DriveType.Removable) || !drive.IsReady) continue;
                if (string.Equals(drive.Name, system, StringComparison.OrdinalIgnoreCase)) continue;
                all.Add(new(drive.Name, drive.VolumeLabel, drive.AvailableFreeSpace, drive.TotalSize, drive.DriveType == DriveType.Removable));
            }
            catch (Exception error) when (error is IOException or UnauthorizedAccessException)
            {
                // A drive that can't be read can't hold a backup.
            }
        }
        return all;
    }

    public IReadOnlyList<string> Folders()
    {
        var home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        Environment.SpecialFolder[] usual =
            [Environment.SpecialFolder.Desktop, Environment.SpecialFolder.MyDocuments, Environment.SpecialFolder.MyMusic, Environment.SpecialFolder.MyPictures, Environment.SpecialFolder.MyVideos];
        return [.. usual.Select(Environment.GetFolderPath).Append(Path.Combine(home, "Downloads")).Where(Directory.Exists).Distinct()];
    }
}
