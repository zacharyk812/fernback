namespace Fernback.Core.Models;

/// <summary>Timeline paths use "/", so C:\Users\ana is "/C/Users/ana".</summary>
public static class TimelinePath
{
    public const string Root = "/";

    public static string FromSystem(string path)
    {
        if (path.StartsWith(@"\\?\", StringComparison.Ordinal)) path = path[4..]; // How Windows writes long paths.
        var parts = path.Split(['\\', '/'], StringSplitOptions.RemoveEmptyEntries);
        if (parts.Length > 0 && parts[0] is [var drive, ':'] && char.IsAsciiLetter(drive)) parts[0] = $"{drive}";
        return Root + string.Join('/', parts);
    }

    public static string ToSystem(string path)
    {
        var parts = path.Split('/', StringSplitOptions.RemoveEmptyEntries);
        if (parts.Length == 0 || !IsDrive(parts[0])) return path;
        return parts.Length == 1 ? $@"{parts[0]}:\" : $@"{parts[0]}:\{string.Join('\\', parts[1..])}";
    }

    public static string Parent(string path)
    {
        var slash = path.TrimEnd('/').LastIndexOf('/');
        return slash <= 0 ? Root : path[..slash];
    }

    public static string Name(string path)
    {
        var name = path.TrimEnd('/').Split('/')[^1];
        return IsDrive(name) && Parent(path) == Root ? $"{name}:" : name;
    }

    /// <summary>Windows paths ignore case.</summary>
    public static bool IsInside(string path, string folder) =>
        folder == Root
        || path.Equals(folder, StringComparison.OrdinalIgnoreCase)
        || path.StartsWith(folder.TrimEnd('/') + "/", StringComparison.OrdinalIgnoreCase);

    private static bool IsDrive(string part) => part.Length == 1 && char.IsAsciiLetter(part[0]);
}
