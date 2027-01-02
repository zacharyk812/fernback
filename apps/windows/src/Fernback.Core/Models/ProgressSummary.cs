using System.Globalization;
using Fernback.Core.Agent;

namespace Fernback.Core.Models;

/// <summary>How far a backup is. The percentage is missing until everything is counted.</summary>
public sealed record ProgressSummary(double? Percent, string Text)
{
    public bool IsCounting => Percent is null;
    public double Value => Percent ?? 0;
    public bool HasText => Text.Length > 0;

    /// <summary>A whole percentage that only reaches 100 by being done.</summary>
    public string Whole => Percent is { } percent ? $"{Math.Clamp(Math.Floor(percent), 0, 99)}%" : "";

    public static ProgressSummary? Create(AgentStatus status) => status switch
    {
        { Phase: not Phase.BackingUp } => null,
        { Progress: null } => new(null, ""),
        { Progress: { TotalBytes: > 0 and var total } progress } =>
            new(100.0 * progress.Bytes / total, $"{Format.Size(progress.Bytes)} of {Format.Size(total)}{(progress.SecondsLeft is { } left ? $", {TimeLeft(left)}" : "")}"),
        { Progress: var progress } => new(null, $"{Format.Count(progress.Files, "file", "files")} checked so far"),
    };

    /// <summary>Rounded, since it's only a guess.</summary>
    public static string TimeLeft(long seconds)
    {
        var minutes = Nearest(seconds / 60.0, 1);
        return minutes switch
        {
            _ when seconds < 60 => "less than a minute left",
            <= 5 => $"about {Format.Count(minutes, "minute", "minutes")} left",
            <= 90 => $"about {Nearest(seconds / 60.0, 5)} minutes left",
            _ => $"about {Nearest(seconds / 3600.0, 1).ToString("N0", CultureInfo.CurrentCulture)} hours left",
        };
    }

    private static long Nearest(double value, int step) => (long)Math.Round(value / step, MidpointRounding.AwayFromZero) * step;
}
