using Fernback.Core.Agent;

namespace Fernback.Core.Models;

/// <summary>Follows the agent's status, and drops it the moment the connection ends. It reconnects by itself.</summary>
public sealed class StatusMonitor(IAgent agent, TimeSpan retryDelay)
{
    private static readonly TimeSpan QuickRetry = TimeSpan.FromMilliseconds(200);

    public AgentState State { get; private set; }
    public AgentStatus? Status { get; private set; }

    public event Action? Changed;

    public async Task RunAsync(CancellationToken cancel)
    {
        while (!cancel.IsCancellationRequested)
        {
            var (isThere, delay) = (false, retryDelay);
            try
            {
                await foreach (var status in agent.WatchAsync(cancel))
                {
                    if (status.ApiVersion > AgentStatus.SupportedApiVersion) Set(AgentState.NeedsUpdate, null);
                    else Set(AgentState.Running, status);
                    (isThere, delay) = (true, QuickRetry < retryDelay ? QuickRetry : retryDelay);
                }
            }
            catch (AgentException error) when (error.Code == AgentException.Busy)
            {
                isThere = true; // It asks to wait while it makes a new timeline.
            }
            catch (AgentException)
            {
            }
            catch (OperationCanceledException)
            {
                return;
            }

            // The agent also closes connections it can't keep up with, so check before saying it isn't running.
            Set(isThere ? AgentState.Connecting : AgentState.NotRunning, null);
            await Task.Delay(delay, cancel).ConfigureAwait(ConfigureAwaitOptions.SuppressThrowing | ConfigureAwaitOptions.ContinueOnCapturedContext);
        }
    }

    private void Set(AgentState state, AgentStatus? status)
    {
        if (State == state && status is null && Status is null) return;
        (State, Status) = (state, status);
        Changed?.Invoke();
    }
}
