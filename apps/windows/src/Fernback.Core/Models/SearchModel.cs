using Fernback.Core.Agent;

namespace Fernback.Core.Models;

public sealed class SearchModel(Session session) : Observable, IDisposable
{
    public const int Limit = 200;
    private static readonly TimeSpan TypingPause = TimeSpan.FromMilliseconds(250);

    public Loader Loader { get; } = new(session.BusyDelay);
    public string Text { get; private set; } = "";
    public IReadOnlyList<EntryItem> Results { get; private set; } = [];
    public bool HasResults => Results.Count > 0;
    public bool IsEmpty => Text.Length > 0 && !Loader.IsLoading && !Loader.HasError && Results.Count == 0;

    public string Title => Text.Length == 0 ? "Search all backups" : $"Results for “{Text}”";
    public string Count => Results.Count switch
    {
        0 => "",
        Limit => $"Showing the first {Limit}. Type more to narrow it down.",
        var count => $"{Format.Count(count, "match", "matches")}, including deleted files",
    };

    public async Task SearchAsync(string text)
    {
        text = text.Trim();
        if (text == Text) return;
        Text = text;
        if (text.Length == 0)
        {
            Loader.Cancel();
            Results = [];
            Raise(null);
            return;
        }
        Raise(null);
        await Loader.RunAsync(async cancel =>
        {
            await Task.Delay(TypingPause, cancel);
            var found = await session.Agent.SearchAsync(text, Limit, cancel);
            cancel.ThrowIfCancellationRequested();
            Results = [.. found.Select(entry => new EntryItem(entry, entry.Snapshot, session.Now, showLocation: true, isDeleted: !entry.IsCurrent))];
        });
        Raise(null);
    }

    public void Dispose() => Loader.Dispose();
}
