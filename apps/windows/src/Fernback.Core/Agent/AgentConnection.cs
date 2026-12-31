using System.IO.Pipes;
using System.Text;
using System.Text.Json;

namespace Fernback.Core.Agent;

/// <summary>One named pipe connection that speaks JSON-RPC 2.0, one object per line.</summary>
internal sealed class AgentConnection : IAsyncDisposable
{
    private static readonly TimeSpan ConnectTimeout = TimeSpan.FromSeconds(2);
    private static readonly UTF8Encoding Utf8 = new(encoderShouldEmitUTF8Identifier: false);

    private readonly NamedPipeClientStream _pipe;
    private readonly StreamReader _reader;
    private int _lastId;

    public Task<Message>? PendingRead { get; set; }

    private AgentConnection(NamedPipeClientStream pipe)
    {
        _pipe = pipe;
        _reader = new StreamReader(pipe, Utf8, leaveOpen: true);
    }

    public static async Task<AgentConnection> OpenAsync(string pipeName, CancellationToken cancel)
    {
        // CurrentUserOnly checks who owns the pipe, so another account can't pose as the agent and get the password.
        var pipe = new NamedPipeClientStream(
            ".", pipeName, PipeDirection.InOut, PipeOptions.Asynchronous | PipeOptions.CurrentUserOnly);
        try
        {
            await pipe.ConnectAsync(ConnectTimeout, cancel).ConfigureAwait(false);
            return new AgentConnection(pipe);
        }
        catch (Exception error)
        {
            await pipe.DisposeAsync().ConfigureAwait(false);
            if (error is TimeoutException or IOException or UnauthorizedAccessException)
                throw new AgentUnavailableException();
            throw;
        }
    }

    public async Task<int> SendAsync(string method, object? parameters, CancellationToken cancel)
    {
        var id = ++_lastId;
        var request = new Dictionary<string, object> { ["jsonrpc"] = "2.0", ["id"] = id, ["method"] = method };
        if (parameters is not null) request["params"] = parameters;
        var line = JsonSerializer.SerializeToUtf8Bytes(request, Wire.Json);
        try
        {
            await _pipe.WriteAsync(line, cancel).ConfigureAwait(false);
            await _pipe.WriteAsync("\n"u8.ToArray(), cancel).ConfigureAwait(false);
            return id;
        }
        catch (IOException)
        {
            throw new AgentUnavailableException();
        }
        finally
        {
            Array.Clear(line); // It may hold the password.
        }
    }

    public async Task<JsonElement> CallAsync(string method, object? parameters, CancellationToken cancel)
    {
        var id = await SendAsync(method, parameters, cancel).ConfigureAwait(false);
        while (true)
        {
            var message = await ReadAsync(cancel).ConfigureAwait(false);
            if (message.IsReplyTo(id)) return message.Result();
        }
    }

    public async Task<Message> ReadAsync(CancellationToken cancel)
    {
        try
        {
            var line = await _reader.ReadLineAsync(cancel).ConfigureAwait(false) ?? throw new AgentUnavailableException();
            using var document = JsonDocument.Parse(line);
            if (document.RootElement.ValueKind != JsonValueKind.Object) throw new JsonException("Expected an object.");
            return new Message(document.RootElement.Clone());
        }
        catch (IOException)
        {
            throw new AgentUnavailableException();
        }
    }

    public async ValueTask DisposeAsync()
    {
        _reader.Dispose();
        await _pipe.DisposeAsync().ConfigureAwait(false);
    }

    internal readonly record struct Message(JsonElement Json)
    {
        public bool IsReplyTo(int id) =>
            Json.TryGetProperty("id", out var value)
            && ((value.ValueKind == JsonValueKind.Number && value.TryGetInt32(out var number) && number == id)
                || (value.ValueKind == JsonValueKind.Null && Json.TryGetProperty("error", out _)));

        public bool IsNotification(string method) =>
            !Json.TryGetProperty("id", out _)
            && Json.TryGetProperty("method", out var name) && name.ValueKind == JsonValueKind.String && name.GetString() == method;

        public JsonElement Params() => Json.GetProperty("params");

        public JsonElement Result()
        {
            if (Json.TryGetProperty("error", out var error) && error.ValueKind == JsonValueKind.Object)
                throw new AgentException(error.GetProperty("message").GetString() ?? "Something went wrong.", error.GetProperty("code").GetInt32());
            return Json.TryGetProperty("result", out var result) ? result : throw new JsonException("The reply has no result.");
        }
    }
}
