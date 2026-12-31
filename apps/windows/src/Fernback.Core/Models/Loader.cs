using Fernback.Core.Agent;

namespace Fernback.Core.Models;

/// <summary>
/// Runs one load at a time. Starting a new one cancels the last, so late answers never replace newer ones.
/// While the agent is still getting its timeline ready, it keeps trying.
/// </summary>
public sealed class Loader(TimeSpan busyDelay) : Observable, IDisposable
{
    private CancellationTokenSource? _current;
    private bool _isLoading;
    private bool _isPreparing;
    private string? _error;

    public bool IsLoading { get => _isLoading; private set => Set(ref _isLoading, value); }
    public bool IsPreparing { get => _isPreparing; private set => Set(ref _isPreparing, value); }
    public string? Error { get => _error; private set { if (Set(ref _error, value)) Raise(nameof(HasError)); } }
    public bool HasError => Error is not null;

    public async Task RunAsync(Func<CancellationToken, Task> load)
    {
        Cancel();
        var mine = _current = new CancellationTokenSource();
        IsLoading = true;
        Error = null;
        try
        {
            await Busy.RetryAsync(() => load(mine.Token), busyDelay, () => IsPreparing = mine == _current, mine.Token);
        }
        catch (OperationCanceledException) when (mine.IsCancellationRequested)
        {
        }
        catch (AgentException error) when (mine == _current)
        {
            Error = error.Message;
        }
        catch (AgentException)
        {
        }
        finally
        {
            if (mine == _current) IsLoading = IsPreparing = false;
        }
    }

    public void Cancel()
    {
        _current?.Cancel();
        _current?.Dispose();
        _current = null;
        IsLoading = IsPreparing = false;
    }

    public void Dispose() => Cancel();
}
