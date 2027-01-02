using Fernback.Core.Agent;

namespace Fernback.Core.Models;

/// <summary>A backup worth jumping to.</summary>
public sealed record BackupMoment(string Name, Snapshot Snapshot, string When)
{
    /// <summary>The latest backup, the last ones from at least a day, a week, and a month ago, and the oldest.</summary>
    public static IReadOnlyList<BackupMoment> Pick(IReadOnlyList<Snapshot> snapshots, DateTimeOffset now)
    {
        if (snapshots.Count == 0) return [];
        var (oldest, latest) = (snapshots[0], snapshots[^1]);
        var moments = new List<BackupMoment>();
        Add("Latest backup", latest);
        AddBefore("A day ago", now.AddDays(-1));
        AddBefore("A week ago", now.AddDays(-7));
        AddBefore("A month ago", now.AddMonths(-1));
        if (oldest != latest) Add("Oldest backup", oldest);
        return moments;

        void AddBefore(string name, DateTimeOffset time)
        {
            var found = snapshots.LastOrDefault(snapshot => snapshot.Time <= time.ToUnixTimeSeconds());
            if (found is not null && found != oldest && found != moments[^1].Snapshot) Add(name, found);
        }

        void Add(string name, Snapshot snapshot) => moments.Add(new(name, snapshot, Format.Brief(snapshot.Time, now)));
    }
}
