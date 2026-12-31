using System.Collections.ObjectModel;
using Fernback.Core.Agent;

namespace Fernback.Core.Models;

/// <summary>What the whole app shares: the agent, its status, and messages. Use it from the UI thread only.</summary>
public sealed class Session : Observable
{
    private readonly StatusMonitor _monitor;
    private readonly ProblemTracker _tracker;

    public Session(IAgent agent, Preferences preferences, TimeProvider time, TimeSpan? retryDelay = null)
    {
        Agent = agent;
        Preferences = preferences;
        Time = time;
        _tracker = new ProblemTracker(preferences.SeenProblems);
        _monitor = new StatusMonitor(agent, retryDelay ?? TimeSpan.FromSeconds(5));
        _monitor.Changed += OnStatusChanged;
    }

    public IAgent Agent { get; }
    public Preferences Preferences { get; }
    public TimeProvider Time { get; }
    /// <summary>How long to wait before asking a busy agent again.</summary>
    public TimeSpan BusyDelay { get; init; } = TimeSpan.FromSeconds(2);

    public Func<string, bool> FolderExists { get; init; } = Directory.Exists;

    public DateTimeOffset Now => Time.GetLocalNow();

    public AgentState State => _monitor.State;
    public AgentStatus? Status => _monitor.Status;
    public StatusSummary Summary => StatusSummary.Create(State, Status, Now);
    public ObservableCollection<Notice> Notices { get; } = [];

    /// <summary>Problems that just appeared and are worth a notification.</summary>
    public event Action<IReadOnlyList<Problem>>? NewProblems;

    /// <summary>The status changed, or enough time passed that its wording might have.</summary>
    public event Action? Changed;

    public Task RunAsync(CancellationToken cancel) => _monitor.RunAsync(cancel);

    /// <summary>Call every minute or so: "protected" expires with time, not only with news from the agent.</summary>
    public void Refresh() => Changed?.Invoke();

    public Task BackUpAsync() => TryAsync("Couldn't start a backup", async () =>
    {
        await Agent.BackUpAsync();
        if (Status is { IsConnected: false }) Notices.Add(new Notice("Your backup starts once the drive is connected"));
    });

    public Task TestAsync() => TryAsync("Couldn't start a restore test", () => Agent.TestAsync());

    /// <summary>Restores into one folder, or each item to where it was. Stops at the first error.</summary>
    public async Task RestoreAsync(IReadOnlyList<EntryItem> items, string? target = null)
    {
        if (items.Count == 0) return;
        var notice = new Notice($"Restoring {NameOf(items)}") { IsBusy = true };
        Notices.Add(notice);
        var restored = new List<string>();
        foreach (var item in items)
        {
            var folder = target ?? item.Location;
            try
            {
                if (!Agent.IsDemo && !FolderExists(folder)) throw new AgentException($"The folder {folder} no longer exists. Use Restore to choose another place.");
                await Busy.RetryAsync(async () => restored.Add(await Agent.RestoreAsync(item.Entry.Path, item.Snapshot, folder)), BusyDelay, () => notice.Explain("Getting your backups ready first."));
            }
            catch (AgentException error)
            {
                var others = restored.Count > 0 ? $"\nRestored before that:\n{Listed(restored)}" : items.Count > 1 ? "\nNothing was restored." : "";
                notice.Finish(NoticeKind.Error, $"Couldn't restore {item.Name}", error.Message + others, Agent.IsDemo ? null : restored);
                return;
            }
        }
        if (Agent.IsDemo) notice.Finish(NoticeKind.Success, "Restored in the demo", $"The demo doesn't write any files. A real backup would restore to:\n{Listed(restored)}");
        else notice.Finish(NoticeKind.Success, $"Restored {NameOf(items)}", Listed(restored), restored);
    }

    /// <summary>One item's name, or how many there are.</summary>
    public static string NameOf(IReadOnlyList<EntryItem> items) => items is [var item] ? item.Name : $"{items.Count:N0} items";

    private static string Listed(List<string> paths)
    {
        const int most = 5;
        var more = paths.Count > most ? $"\nand {paths.Count - most:N0} more" : "";
        return string.Join('\n', paths.Take(most)) + more;
    }

    private async Task TryAsync(string failure, Func<Task> action)
    {
        try
        {
            await action();
        }
        catch (AgentException error)
        {
            var notice = new Notice(failure);
            notice.Finish(NoticeKind.Error, failure, error.Message);
            Notices.Add(notice);
        }
    }

    private void OnStatusChanged()
    {
        if (Status is { IsSetUp: true } status)
        {
            var before = _tracker.Seen;
            var fresh = _tracker.Update(status.Problems);
            if (!_tracker.Seen.SequenceEqual(before)) Preferences.SeenProblems = [.. _tracker.Seen];
            if (fresh.Count > 0) NewProblems?.Invoke(fresh);
        }
        Changed?.Invoke();
    }
}
