using Fernback.Core.Agent;

namespace Fernback.Core.Models;

internal static class Busy
{
    /// <summary>The agent answers "busy" while it puts the timeline together, so wait and ask again.</summary>
    public static async Task RetryAsync(Func<Task> action, TimeSpan delay, Action onBusy, CancellationToken cancel = default)
    {
        while (true)
        {
            try
            {
                await action();
                return;
            }
            catch (AgentException error) when (error.Code == AgentException.Busy)
            {
                onBusy();
            }
            await Task.Delay(delay, cancel);
        }
    }
}
