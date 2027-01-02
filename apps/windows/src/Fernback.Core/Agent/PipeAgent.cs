using System.Runtime.CompilerServices;
using System.Text.Json;

namespace Fernback.Core.Agent;

/// <summary>Talks to the real agent. Each call gets its own connection, so a slow restore never holds up browsing.</summary>
public sealed class PipeAgent(string pipeName) : IAgent
{
    public TimeSpan ReplyTimeout { get; init; } = TimeSpan.FromSeconds(30);
    public TimeSpan CheckInterval { get; init; } = TimeSpan.FromMinutes(1);

    public bool IsDemo => false;

    public static string PipeName(string userSid) => $"fernback-{userSid}";

    public async IAsyncEnumerable<AgentStatus> WatchAsync([EnumeratorCancellation] CancellationToken cancel = default)
    {
        var connection = await AgentConnection.OpenAsync(pipeName, cancel).ConfigureAwait(false);
        await using var closing = connection.ConfigureAwait(false);

        var pending = await connection.SendAsync("subscribe", null, cancel).ConfigureAwait(false);
        var waiting = true;
        while (true)
        {
            var message = await ReadWithinAsync(connection, waiting ? ReplyTimeout : CheckInterval, cancel).ConfigureAwait(false);
            if (message is null)
            {
                // A quiet agent might have hung, so ask again before trusting its last status.
                if (waiting) throw new AgentUnavailableException();
                pending = await connection.SendAsync("status", null, cancel).ConfigureAwait(false);
                waiting = true;
            }
            else if (message.Value.IsReplyTo(pending))
            {
                waiting = false;
                yield return Parse(message.Value.Result, AgentStatus.Parse);
            }
            else if (message.Value.IsNotification("status"))
            {
                yield return Parse(message.Value.Params, AgentStatus.Parse);
            }
        }
    }

    public Task SetUpAsync(string repo, IReadOnlyList<string> sources, string password, bool useExisting = false, CancellationToken cancel = default) =>
        CallAsync("setup", new { repo, sources, password, useExisting }, null, cancel);

    public Task SaveSettingsAsync(IReadOnlyList<string> sources, IReadOnlyList<string> excludes, CancellationToken cancel = default) =>
        CallAsync("settings", new { sources, excludes }, ReplyTimeout, cancel);

    public Task BackUpAsync(CancellationToken cancel = default) => CallAsync("backup", null, ReplyTimeout, cancel);

    public Task TestAsync(CancellationToken cancel = default) => CallAsync("test", null, ReplyTimeout, cancel);

    public Task<IReadOnlyList<Snapshot>> SnapshotsAsync(CancellationToken cancel = default) =>
        ReadListAsync<Snapshot>("snapshots", null, cancel);

    public Task<IReadOnlyList<Entry>> ListAsync(string path, string? snapshot, CancellationToken cancel = default) =>
        ReadListAsync<Entry>("list", new { path, snapshot }, cancel);

    public Task<IReadOnlyList<Entry>> HistoryAsync(string path, CancellationToken cancel = default) =>
        ReadListAsync<Entry>("history", new { path }, cancel);

    public Task<IReadOnlyList<Entry>> SearchAsync(string text, int limit, CancellationToken cancel = default) =>
        ReadListAsync<Entry>("search", new { text, limit }, cancel);

    public Task<IReadOnlyList<Entry>> RecentAsync(string path, int limit, CancellationToken cancel = default) =>
        ReadListAsync<Entry>("recent", new { path, limit }, cancel);

    public async Task<FolderSize> SizeAsync(string path, CancellationToken cancel = default)
    {
        var result = await CallAsync("size", new { path }, ReplyTimeout, cancel).ConfigureAwait(false);
        return Parse(() => result, json => json.Deserialize<FolderSize>(Wire.Json) ?? throw new JsonException("No size."));
    }

    public async Task<string> RestoreAsync(string path, string? snapshot, string target, CancellationToken cancel = default)
    {
        var result = await CallAsync("restore", new { path, snapshot, target }, null, cancel).ConfigureAwait(false);
        return Parse(() => result, json => json.GetProperty("path").GetString() ?? throw new JsonException("No path."));
    }

    private async Task<IReadOnlyList<T>> ReadListAsync<T>(string method, object? parameters, CancellationToken cancel)
    {
        var result = await CallAsync(method, parameters, ReplyTimeout, cancel).ConfigureAwait(false);
        return Parse(() => result, json => json.Deserialize<List<T>>(Wire.Json) ?? []);
    }

    private async Task<JsonElement> CallAsync(string method, object? parameters, TimeSpan? timeout, CancellationToken cancel)
    {
        using var limit = CancellationTokenSource.CreateLinkedTokenSource(cancel);
        if (timeout is { } wait) limit.CancelAfter(wait);
        try
        {
            var connection = await AgentConnection.OpenAsync(pipeName, limit.Token).ConfigureAwait(false);
            await using var closing = connection.ConfigureAwait(false);
            return await connection.CallAsync(method, parameters, limit.Token).ConfigureAwait(false);
        }
        catch (OperationCanceledException) when (!cancel.IsCancellationRequested)
        {
            throw new AgentException("Fernback took too long to answer. Try again in a moment.");
        }
        catch (Exception error) when (IsBadReply(error))
        {
            throw Unexpected();
        }
    }

    private static async Task<AgentConnection.Message?> ReadWithinAsync(
        AgentConnection connection, TimeSpan timeout, CancellationToken cancel)
    {
        // Canceling a read could lose half a line, so keep the read and only stop waiting for it.
        var read = connection.PendingRead ??= connection.ReadAsync(cancel);
        try
        {
            var message = await read.WaitAsync(timeout, cancel).ConfigureAwait(false);
            connection.PendingRead = null;
            return message;
        }
        catch (TimeoutException)
        {
            return null;
        }
        catch (JsonException)
        {
            throw Unexpected();
        }
    }

    private static T Parse<T>(Func<JsonElement> read, Func<JsonElement, T> parse)
    {
        try
        {
            return parse(read());
        }
        catch (Exception error) when (IsBadReply(error))
        {
            throw Unexpected();
        }
    }

    private static bool IsBadReply(Exception error) =>
        error is JsonException or KeyNotFoundException or InvalidOperationException or FormatException;

    private static AgentException Unexpected() =>
        new("Fernback's background agent sent an answer this app doesn't understand. Update Fernback, then try again.");
}
