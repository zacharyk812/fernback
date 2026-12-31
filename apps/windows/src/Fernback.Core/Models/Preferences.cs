using System.Text.Json;

namespace Fernback.Core.Models;

public enum AppTheme { System, Light, Dark }

/// <summary>This app's own settings. The backup's settings belong to the agent.</summary>
public sealed class Preferences
{
    private readonly string? _file;
    private Data _data = new();

    /// <summary>Pass null to keep everything in memory.</summary>
    public Preferences(string? file)
    {
        _file = file;
        if (file is null) return;
        try
        {
            _data = JsonSerializer.Deserialize<Data>(File.ReadAllText(file)) ?? new();
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or JsonException)
        {
            // Missing or damaged, so start with the defaults.
        }
    }

    public AppTheme Theme { get => _data.Theme; set => Save(_data with { Theme = value }); }

    /// <summary>Closing the window leaves the icon, so problems can still be reported.</summary>
    public bool KeepInNotificationArea { get => _data.KeepInNotificationArea; set => Save(_data with { KeepInNotificationArea = value }); }

    public IReadOnlyList<string> SeenProblems { get => _data.SeenProblems ?? []; set => Save(_data with { SeenProblems = value }); }

    private void Save(Data data)
    {
        _data = data;
        if (_file is null) return;
        try
        {
            Directory.CreateDirectory(Path.GetDirectoryName(_file)!);
            File.WriteAllText(_file, JsonSerializer.Serialize(data));
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            // These are only conveniences, so losing them isn't worth interrupting anyone.
        }
    }

    private sealed record Data
    {
        public AppTheme Theme { get; init; }
        public bool KeepInNotificationArea { get; init; } = true;
        public IReadOnlyList<string>? SeenProblems { get; init; }
    }
}
