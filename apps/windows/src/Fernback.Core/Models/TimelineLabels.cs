using Fernback.Core.Agent;

namespace Fernback.Core.Models;

public sealed record TimelineLabel(int Index, string Text);

/// <summary>Chooses which days to name under the timeline without crowding it.</summary>
public static class TimelineLabels
{
    public static IReadOnlyList<TimelineLabel> Pick(IReadOnlyList<Snapshot> snapshots, DateTimeOffset now, double width, double labelWidth)
    {
        var labels = new List<TimelineLabel>();
        if (snapshots.Count == 0) return labels;
        var step = snapshots.Count > 1 ? width / (snapshots.Count - 1) : 0;
        var limit = width - labelWidth / 2;

        // The newest days matter most, so start there. Name each day where it begins.
        for (var i = snapshots.Count - 1; i >= 0; i--)
        {
            var day = Format.Local(snapshots[i].Time);
            if (i > 0 && Format.Local(snapshots[i - 1].Time).Date == day.Date) continue;
            var at = i * step;
            if (at > limit || at < labelWidth / 2) continue;
            labels.Insert(0, new(i, Format.Day(day, now)));
            limit = at - labelWidth;
        }
        return labels;
    }
}
