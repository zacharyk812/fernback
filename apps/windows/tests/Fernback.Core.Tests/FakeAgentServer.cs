using System.IO;
using System.IO.Pipes;
using System.Text;
using System.Text.Json;
using Fernback.Core.Agent;

namespace Fernback.Testing;

/// <summary>Serves any IAgent over a real named pipe, following docs/api.md.</summary>
public sealed class FakeAgentServer : IAsyncDisposable
{
    private readonly IAgent _agent;
    private readonly string _pipeName;
    private readonly CancellationTokenSource _stop = new();
    private CancellationTokenSource _drop = new();
    private readonly Task _accepting;
    private readonly List<Task> _clients = [];

    public FakeAgentServer(IAgent agent, string pipeName)
    {
        (_agent, _pipeName) = (agent, pipeName);
        _accepting = AcceptAsync();
    }

    /// <summary>Replaces the reply line for a method, to test bad or missing answers.</summary>
    public Dictionary<string, string> RawReplies { get; } = [];

    public List<string> Requests { get; } = [];

    /// <summary>Hangs up on everyone, as the agent does when an app stops reading.</summary>
    public void DropConnections() => Interlocked.Exchange(ref _drop, new CancellationTokenSource()).Cancel();

    public async ValueTask DisposeAsync()
    {
        await _stop.CancelAsync();
        await _accepting;
        await Task.WhenAll(_clients);
        _stop.Dispose();
    }

    private async Task AcceptAsync()
    {
        try
        {
            while (true)
            {
                var pipe = new NamedPipeServerStream(_pipeName, PipeDirection.InOut, NamedPipeServerStream.MaxAllowedServerInstances,
                    PipeTransmissionMode.Byte, PipeOptions.Asynchronous | PipeOptions.CurrentUserOnly);
                try
                {
                    await pipe.WaitForConnectionAsync(_stop.Token);
                }
                catch
                {
                    await pipe.DisposeAsync();
                    throw;
                }
                _clients.Add(ServeAsync(pipe));
            }
        }
        catch (OperationCanceledException)
        {
        }
    }

    private async Task ServeAsync(NamedPipeServerStream pipe)
    {
        await using var closing = pipe;
        using var gone = CancellationTokenSource.CreateLinkedTokenSource(_stop.Token, _drop.Token);
        using var writing = new SemaphoreSlim(1);
        var following = Task.CompletedTask;
        try
        {
            using var reader = new StreamReader(pipe, leaveOpen: true);
            while (await reader.ReadLineAsync(gone.Token) is { } line)
            {
                using var request = JsonDocument.Parse(line);
                var method = request.RootElement.GetProperty("method").GetString()!;
                lock (Requests) Requests.Add(line);
                if (RawReplies.TryGetValue(method, out var raw))
                {
                    if (raw.Length > 0) await SendAsync(raw);
                    continue;
                }
                var id = request.RootElement.GetProperty("id").GetInt32();
                if (method == "subscribe")
                {
                    following = FollowAsync(id);
                    continue;
                }
                await SendAsync(JsonSerializer.Serialize(await AnswerAsync(id, method, request.RootElement), Wire.Json));
            }
        }
        catch (Exception error) when (error is IOException or OperationCanceledException)
        {
        }
        await gone.CancelAsync();
        await following;

        async Task FollowAsync(int id)
        {
            try
            {
                var isFirst = true;
                await foreach (var status in _agent.WatchAsync(gone.Token))
                {
                    object message = isFirst ? new { jsonrpc = "2.0", id, result = status } : new { jsonrpc = "2.0", method = "status", @params = status };
                    isFirst = false;
                    await SendAsync(JsonSerializer.Serialize(message, Wire.Json));
                }
            }
            catch (Exception error) when (error is IOException or OperationCanceledException or AgentException)
            {
            }
        }

        async Task SendAsync(string line)
        {
            await writing.WaitAsync(gone.Token);
            try
            {
                await pipe.WriteAsync(Encoding.UTF8.GetBytes(line + "\n"), gone.Token);
            }
            finally
            {
                writing.Release();
            }
        }
    }

    private async Task<object> AnswerAsync(int id, string method, JsonElement request)
    {
        try
        {
            return new { jsonrpc = "2.0", id, result = await RunAsync(method, request.TryGetProperty("params", out var given) ? given : default) };
        }
        catch (AgentException error)
        {
            return new { jsonrpc = "2.0", id, error = new { code = error.Code, message = error.Message } };
        }
    }

    private async Task<object> RunAsync(string method, JsonElement given)
    {
        switch (method)
        {
            case "status":
                await foreach (var status in _agent.WatchAsync()) return status;
                throw new AgentUnavailableException();
            case "setup":
                await _agent.SetUpAsync(Text("repo")!, List("sources"), Text("password")!, given.GetProperty("useExisting").GetBoolean());
                return new { };
            case "settings":
                await _agent.SaveSettingsAsync(List("sources"), List("excludes"));
                return new { };
            case "backup":
                await _agent.BackUpAsync();
                return new { };
            case "test":
                await _agent.TestAsync();
                return new { };
            case "snapshots":
                return await _agent.SnapshotsAsync();
            case "list":
                return await _agent.ListAsync(Text("path")!, Text("snapshot"));
            case "history":
                return await _agent.HistoryAsync(Text("path")!);
            case "search":
                return await _agent.SearchAsync(Text("text")!, given.GetProperty("limit").GetInt32());
            case "recent":
                return await _agent.RecentAsync(Text("path")!, given.GetProperty("limit").GetInt32());
            case "size":
                return await _agent.SizeAsync(Text("path")!);
            case "restore":
                return new { path = await _agent.RestoreAsync(Text("path")!, Text("snapshot"), Text("target")!) };
            default:
                throw new AgentException("Method not found", -32601);
        }

        string? Text(string name) => given.GetProperty(name).GetString();
        List<string> List(string name) => [.. given.GetProperty(name).EnumerateArray().Select(item => item.GetString()!)];
    }
}
