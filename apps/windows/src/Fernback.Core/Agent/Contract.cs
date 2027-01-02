using System.Text.Json;
using System.Text.Json.Serialization;

namespace Fernback.Core.Agent;

// The types in docs/api.md.

[JsonConverter(typeof(PhaseConverter))]
public enum Phase { Unknown, Idle, BackingUp, Proving, CleaningUp, WaitingForDrive, WaitingForPower, WaitingToRetry }

[JsonConverter(typeof(EntryKindConverter))]
public enum EntryKind { Other, File, Folder, Link }

public sealed record ProofFailure(string Path, string Error);

/// <summary>Worth interrupting the user for. The code stays the same, but the message may change.</summary>
public sealed record Problem(string Code, string Message)
{
    public const string NoRecentBackup = "no_recent_backup", BackupsFailing = "backups_failing", RestoreTestFailed = "restore_test_failed",
        RestoreTestOverdue = "restore_test_overdue", Unreadable = "unreadable", ClockWrong = "clock_wrong";
}

public sealed record Snapshot(string Id, long Time, bool IsFull);

public sealed record SnapshotRef(string Id, long Time);

public sealed record Entry
{
    public required string Path { get; init; }
    public required string Name { get; init; }
    public EntryKind Kind { get; init; }
    public long? Size { get; init; }
    public long? Modified { get; init; }
    public SnapshotRef? First { get; init; }
    public SnapshotRef? Last { get; init; }
    public string? Snapshot { get; init; }
    public bool IsCurrent { get; init; }
}

/// <summary>How much is below a folder in the latest backup.</summary>
public sealed record FolderSize(long Files, long Bytes);

/// <summary>How far a full backup is. The totals are missing while it's still counting.</summary>
public sealed record BackupProgress(long Files, long Bytes, long? TotalFiles, long? TotalBytes, long? SecondsLeft);

public sealed record AgentStatus
{
    public const int SupportedApiVersion = 1;

    public int ApiVersion { get; init; }
    public bool IsSetUp { get; init; }
    public Phase Phase { get; init; }
    public BackupProgress? Progress { get; init; }
    public string? Repo { get; init; }
    public bool IsConnected { get; init; }
    public long? DriveFree { get; init; }
    public long? DriveTotal { get; init; }
    public IReadOnlyList<string> Sources { get => field ?? []; init; }
    public IReadOnlyList<string> Excludes { get => field ?? []; init; }
    public long? LastBackup { get; init; }
    public long? NextBackup { get; init; }
    public long? LastAttempt { get; init; }
    public int Failures { get; init; }
    public string? Error { get; init; }
    public long? LastProof { get; init; }
    public int? ProvenFiles { get; init; }
    public IReadOnlyList<ProofFailure> ProofFailures { get => field ?? []; init; }
    public IReadOnlyList<string> Unreadable { get => field ?? []; init; }
    public IReadOnlyList<string> Warnings { get => field ?? []; init; }
    public long? LastCleanup { get; init; }
    public IReadOnlyList<Problem> Problems { get => field ?? []; init; }

    public static AgentStatus Parse(JsonElement json)
    {
        // Until setup is done, or with a newer API, the other fields mean nothing and may not even parse.
        var header = json.Deserialize<Header>(Wire.Json) ?? throw new JsonException("The status is empty.");
        return header is { IsSetUp: true, ApiVersion: SupportedApiVersion }
            ? json.Deserialize<AgentStatus>(Wire.Json)!
            : new AgentStatus { ApiVersion = header.ApiVersion, IsSetUp = header.IsSetUp == true };
    }

    private sealed record Header(int ApiVersion, bool? IsSetUp);
}

internal sealed class PhaseConverter : JsonConverter<Phase>
{
    public override Phase Read(ref Utf8JsonReader reader, Type type, JsonSerializerOptions options) => reader.GetString() switch
    {
        "idle" => Phase.Idle,
        "backing_up" => Phase.BackingUp,
        "proving" => Phase.Proving,
        "cleaning_up" => Phase.CleaningUp,
        "waiting_for_drive" => Phase.WaitingForDrive,
        "waiting_for_power" => Phase.WaitingForPower,
        "waiting_to_retry" => Phase.WaitingToRetry,
        _ => Phase.Unknown,
    };

    public override void Write(Utf8JsonWriter writer, Phase value, JsonSerializerOptions options) =>
        writer.WriteStringValue(JsonNamingPolicy.SnakeCaseLower.ConvertName(value.ToString()));
}

internal sealed class EntryKindConverter : JsonConverter<EntryKind>
{
    public override EntryKind Read(ref Utf8JsonReader reader, Type type, JsonSerializerOptions options) => reader.GetString() switch
    {
        "file" => EntryKind.File,
        "folder" => EntryKind.Folder,
        "link" => EntryKind.Link,
        _ => EntryKind.Other,
    };

    public override void Write(Utf8JsonWriter writer, EntryKind value, JsonSerializerOptions options) =>
        writer.WriteStringValue(JsonNamingPolicy.SnakeCaseLower.ConvertName(value.ToString()));
}

public static class Wire
{
    public static JsonSerializerOptions Json { get; } = new() { PropertyNamingPolicy = JsonNamingPolicy.CamelCase };
}
