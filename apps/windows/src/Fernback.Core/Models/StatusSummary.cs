using Fernback.Core.Agent;

namespace Fernback.Core.Models;

public enum AgentState { Connecting, Running, NotRunning, NeedsUpdate }

public enum Level { Neutral, Good, Working, Attention, Offline }

/// <summary>What to say about the backup, in one line and a bit more.</summary>
public sealed record StatusSummary(Level Level, string Title, string Detail)
{
    private const long Day = 24 * 60 * 60;
    private const long ClockSlack = 60 * 60;

    /// <summary>The exact times behind the relative ones in the detail.</summary>
    public string Times { get; init; } = "";

    /// <summary>The detail for the notification area, where the window might be closed.</summary>
    public string Tip { get => field ?? Detail; init; }

    /// <summary>The only place that decides whether the app may say "protected".</summary>
    public static bool IsProtected(AgentStatus status, DateTimeOffset now)
    {
        var age = now.ToUnixTimeSeconds() - status.LastBackup;
        return status.IsSetUp && status.Problems.Count == 0 && age is >= -ClockSlack and < Day;
    }

    public static StatusSummary Create(AgentState state, AgentStatus? status, DateTimeOffset now) => state switch
    {
        AgentState.Connecting => new(Level.Neutral, "Checking your backup", ""),
        AgentState.NeedsUpdate => new(Level.Offline, "Update Fernback", "This app is older than Fernback's background agent."),
        AgentState.Running when status is not null => ForStatus(status, now),
        _ => new(Level.Offline, "Fernback isn't running", "Backups can't run until its background agent starts."),
    };

    private static StatusSummary ForStatus(AgentStatus status, DateTimeOffset now)
    {
        if (!status.IsSetUp) return new(Level.Neutral, "Set up your backup", "Choose what to back up and where to keep it.");

        if (status is { Phase: Phase.BackingUp, LastBackup: null, Problems: [] })
            return new(Level.Working, "Making your first backup", "You can keep using your PC, and close this window.") { Tip = Activity(status, now) };
        var (level, title) = status switch
        {
            { Problems.Count: > 0 } => (Level.Attention, "Your backup needs attention"),
            _ when IsProtected(status, now) => (IsWorking(status.Phase) ? Level.Working : Level.Good, "Your files are protected"),
            { Phase: Phase.BackingUp } => (Level.Working, "Backing up your files"),
            { LastBackup: null } => (Level.Neutral, "No backup yet"),
            _ => (Level.Attention, "Your last backup is getting old"),
        };
        var activity = Activity(status, now);
        if (status.LastBackup is not { } last)
            return new(level, title, status.Phase == Phase.BackingUp ? $"{activity}\nYou can keep using your PC, and close this window." : activity) { Tip = activity };
        var times = $"Last backup: {Format.Moment(last, now)}{(status.NextBackup is { } next ? $"\nNext backup: {Format.Moment(next, now)}" : "")}";
        return new(level, title, $"Last backup {Format.Ago(last, now)}\n{activity}") { Times = times };
    }

    /// <summary>What the agent is doing or waiting for.</summary>
    public static string Activity(AgentStatus status, DateTimeOffset now) => status switch
    {
        { Phase: Phase.BackingUp } => ProgressSummary.Create(status) is { Percent: not null } progress ? $"Backing up, {progress.Whole}…" : "Backing up…",
        { Phase: Phase.Proving } => "Testing a restore…",
        { Phase: Phase.CleaningUp } => "Removing old backups…",
        { Phase: Phase.WaitingForDrive } => "Waiting for the backup drive",
        { Phase: Phase.WaitingForPower } => "Waiting for more battery",
        { Phase: Phase.WaitingToRetry, NextBackup: { } next } => $"Trying again {Format.Ahead(next, now)}",
        { Phase: Phase.WaitingToRetry } => "Trying again soon",
        { NextBackup: { } next } => $"Next backup {Format.Ahead(next, now)}",
        _ => "Next backup soon",
    };

    /// <summary>While it waits for the drive, the agent already knows to back up.</summary>
    public static bool CanBackUp(AgentStatus status) => status.IsSetUp && !IsWorking(status.Phase) && status.Phase != Phase.WaitingForDrive;

    public static bool CanTest(AgentStatus status) => status is { IsSetUp: true, IsConnected: true, LastBackup: not null } && !IsWorking(status.Phase);

    public static bool IsWorking(Phase phase) => phase is Phase.BackingUp or Phase.Proving or Phase.CleaningUp;
}
