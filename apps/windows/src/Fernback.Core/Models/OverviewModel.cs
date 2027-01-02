using System.Globalization;
using Fernback.Core.Agent;

namespace Fernback.Core.Models;

/// <summary>What the overview and the navigation pane show.</summary>
public sealed class OverviewModel : Observable, IDisposable
{
    private readonly Session _session;
    private readonly BrowseModel _browse;
    private readonly Digest _digest;

    public OverviewModel(Session session, BrowseModel browse, Digest digest)
    {
        (_session, _browse, _digest) = (session, browse, digest);
        _session.Changed += Refresh;
        _browse.PropertyChanged += OnPartChanged;
        _digest.PropertyChanged += OnPartChanged;
        Refresh();
    }

    private AgentStatus Status => _session.Status ?? new AgentStatus();

    public StatusSummary Summary { get; private set; } = null!;
    public IReadOnlyList<Advice> Advice { get; private set; } = [];
    public bool IsWorking => StatusSummary.IsWorking(Status.Phase);
    public ProgressSummary? Progress => ProgressSummary.Create(Status);
    public bool HasProgress => Progress is not null;
    public bool CanBackUp => StatusSummary.CanBackUp(Status);

    /// <summary>Paths and messages worth a look, but not worth an interruption.</summary>
    public IReadOnlyList<string> Details { get; private set; } = [];
    public bool HasDetails => Details.Count > 0;
    public string DetailsTitle => Format.Count(Details.Count, "detail to check", "details to check");

    public bool HasTimeline => _browse.HasSnapshots;
    public string TimelineNote => _browse.Snapshots switch
    {
        [] => "",
        [_] => "1 backup",
        [var oldest, ..] all => $"{Format.Count(all.Count, "backup", "backups")} since {Format.Local(oldest.Time).ToString("MMMM d, yyyy", CultureInfo.CurrentCulture)}",
    };
    public string Moment => _browse.Moment;
    public bool IsLatest => HasTimeline && !_browse.CanGoNewer;
    public IReadOnlyList<BackupMoment> GoBackTo { get; private set; } = [];

    public IReadOnlyList<FolderItem> Folders => _digest.Folders;
    public IReadOnlyList<RecentItem> Recent => _digest.Recent;
    public bool HasRecent => Recent.Count > 0;

    public DriveSummary Drive { get; private set; } = null!;

    public bool HasTestFailures => Status.ProofFailures.Count > 0;
    public string TestResult => Status switch
    {
        { Phase: Phase.Proving } => "Testing now",
        { LastProof: null } => "Not tested yet",
        { ProofFailures.Count: > 0 and var failed } => $"{Format.Count(failed, "file", "files")} didn't pass",
        { ProvenFiles: { } count } => $"{Format.Count(count, "file", "files")} checked",
        _ => "Tested",
    };
    public string LastTest => Status.LastProof is { } time ? Format.Moment(time, _session.Now) : "";
    public bool CanTest => StatusSummary.CanTest(Status);

    public Task BackUpAsync() => _session.BackUpAsync();

    public Task TestAsync() => _session.TestAsync();

    public void Dispose()
    {
        _session.Changed -= Refresh;
        _browse.PropertyChanged -= OnPartChanged;
        _digest.PropertyChanged -= OnPartChanged;
    }

    private void OnPartChanged(object? sender, EventArgs args) => Refresh();

    // Keeping the same list when nothing changed avoids redrawing it.
    private void Refresh()
    {
        Summary = _session.Summary;
        Drive = DriveSummary.Create(Status, _session.Now);
        IReadOnlyList<Advice> advice = Status.IsSetUp ? Models.Advice.For(Status) : [];
        if (!advice.SequenceEqual(Advice)) Advice = advice;
        string[] details = [.. Status.ProofFailures.Select(failure => failure.Path.Length == 0 ? failure.Error : $"{TimelinePath.ToSystem(failure.Path)}: {failure.Error}"), .. Status.Unreadable.Select(ShowPath), .. Status.Warnings];
        if (!details.SequenceEqual(Details)) Details = details;
        var moments = BackupMoment.Pick(_browse.Snapshots, _session.Now);
        if (!moments.SequenceEqual(GoBackTo)) GoBackTo = moments;
        Raise(null);
    }

    // "unreadable" holds a path and a reason in one string.
    private static string ShowPath(string line)
    {
        var colon = line.IndexOf(": ", StringComparison.Ordinal);
        return colon < 0 ? TimelinePath.ToSystem(line) : TimelinePath.ToSystem(line[..colon]) + line[colon..];
    }
}
