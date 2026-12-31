using Fernback.Core.Agent;

namespace Fernback.Core.Models;

/// <summary>The backup drive and what's happening on it.</summary>
public sealed record DriveSummary(string Name, string Folder, bool IsConnected, long? Free, long? Total, string Activity)
{
    public bool HasSpace => IsConnected && Free is not null && Total > 0;
    public double UsedPercent => HasSpace ? 100.0 * (Total!.Value - Free!.Value) / Total.Value : 0;
    public bool IsNearlyFull => UsedPercent >= 90;
    public string Space => HasSpace ? $"{Format.Size(Free)} free of {Format.Size(Total)}" : IsConnected ? "Connected" : "Not connected";
    public string ShortSpace => HasSpace ? $"{Format.Size(Free)} free" : Space;
    public string Description => HasSpace ? $"{UsedPercent:0} percent of the backup drive is used" : Space;

    public static DriveSummary Create(AgentStatus status, DateTimeOffset now)
    {
        var folder = status.Repo ?? "";
        var name = folder is [_, ':', ..] ? $"Backup drive ({folder[..2]})" : "Backup drive"; // Such as "Backup drive (E:)".
        return new(name, folder, status.IsConnected, status.DriveFree, status.DriveTotal, StatusSummary.Activity(status, now));
    }
}
