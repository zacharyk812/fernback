namespace Fernback.Core.Models;

public enum NoticeKind { Info, Success, Error }

/// <summary>A message shown at the top of the window, such as a restore and how it went.</summary>
public sealed class Notice(string title) : Observable
{
    public string Title { get; private set; } = title;
    public string Message { get; private set; } = "";
    public NoticeKind Kind { get; private set; }
    public bool IsBusy { get; init; }
    public bool IsRunning => IsBusy && !_isDone;

    /// <summary>What was restored, to show in File Explorer.</summary>
    public IReadOnlyList<string> Paths { get; private set; } = [];
    public bool HasPaths => Paths.Count > 0;

    private bool _isDone;

    public void Explain(string message)
    {
        Message = message;
        Raise(null);
    }

    public void Finish(NoticeKind kind, string title, string message, IReadOnlyList<string>? paths = null)
    {
        (_isDone, Kind, Title, Message, Paths) = (true, kind, title, message, paths ?? []);
        Raise(null);
    }
}
