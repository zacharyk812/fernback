using Fernback.Core.Models;
using static Fernback.Core.Tests.Setup;

namespace Fernback.Core.Tests;

[TestClass]
public class FormatTests
{
    [TestMethod]
    [DataRow(0L, "0 bytes")]
    [DataRow(1L, "1 byte")]
    [DataRow(1023L, "1023 bytes")]
    [DataRow(1536L, "1.5 KB")]
    [DataRow(49152L, "48 KB")]
    [DataRow(1023L * 1024, "0.99 MB")]
    [DataRow(812_000_000_000L, "756 GB")]
    public void Sizes_match_file_explorer(long bytes, string expected) => Assert.AreEqual(expected, Format.Size(bytes));

    [TestMethod]
    [DataRow(0.5, "Today at 3:00 PM")]
    [DataRow(24, "Yesterday at 3:30 PM")]
    [DataRow(72, "Sunday at 3:30 PM")]
    [DataRow(24 * 20, "Dec 10 at 3:30 PM")]
    [DataRow(24 * 365, "Dec 30, 2025 at 3:30 PM")]
    [DataRow(-24, "Tomorrow at 3:30 PM")]
    public void Moments_read_naturally(double hoursAgo, string expected) =>
        Assert.AreEqual(expected.Replace(' ', ' '), Format.Moment(At(hoursAgo), Now).Replace('\u202f', ' '));

    [TestMethod]
    [DataRow(1, "2:30 PM")]
    [DataRow(24, "Dec 29")]
    [DataRow(24 * 330, "Feb 3")]
    [DataRow(24 * 331, "Feb 2, 2026")]
    public void Dates_have_a_year_only_when_old(double hoursAgo, string expected) =>
        Assert.AreEqual(expected, Format.Brief(At(hoursAgo), Now).Replace('\u202f', ' '));

    [TestMethod]
    public void January_shows_no_year_for_last_month()
    {
        var january = new DateTimeOffset(new DateTime(2027, 1, 2, 9, 0, 0, DateTimeKind.Local));
        Assert.AreEqual("Dec 29", Format.Brief(At(24), january));
        Assert.AreEqual("Nov 30", Format.Brief(At(24 * 30), january));
    }

    [TestMethod]
    [DataRow(-1, "just now")]
    [DataRow(0.5, "30 minutes ago")]
    [DataRow(1.9, "1 hour ago")]
    [DataRow(50, "2 days ago")]
    [DataRow(24 * 20, "Dec 10")]
    public void Ago_gets_less_exact_with_time(double hoursAgo, string expected) => Assert.AreEqual(expected, Format.Ago(At(hoursAgo), Now));

    [TestMethod]
    [DataRow(4, 4, 4)]
    [DataRow(4, 3, 2)]
    [DataRow(5, 4, 3)]
    [DataRow(7, 3, 3)]
    [DataRow(1, 4, 1)]
    [DataRow(0, 0, 1)]
    public void Cards_are_not_left_alone(int count, int room, int expected) => Assert.AreEqual(expected, Format.Columns(count, room));

    [TestMethod]
    public void Only_relative_days_are_lowercase_in_text()
    {
        Assert.StartsWith("today", Format.MomentInText(At(0), Now));
        Assert.StartsWith("Sunday", Format.MomentInText(At(72), Now));
    }

    [TestMethod]
    [DataRow(@"C:\Users\ana", "/C/Users/ana")]
    [DataRow(@"C:\", "/C")]
    [DataRow(@"D:\a b\c.txt", "/D/a b/c.txt")]
    public void Paths_convert_both_ways(string system, string timeline)
    {
        Assert.AreEqual(timeline, TimelinePath.FromSystem(system));
        Assert.AreEqual(system, TimelinePath.ToSystem(timeline));
    }

    [TestMethod]
    public void Long_path_prefixes_are_dropped() => Assert.AreEqual("/C/Users/ana", TimelinePath.FromSystem(@"\\?\C:\Users\ana"));

    [TestMethod]
    public void Paths_know_their_place()
    {
        Assert.AreEqual("/C/Users", TimelinePath.Parent("/C/Users/ana"));
        Assert.AreEqual("/", TimelinePath.Parent("/C"));
        Assert.AreEqual("C:", TimelinePath.Name("/C"));
        Assert.IsTrue(TimelinePath.IsInside("/c/users/ana/x", "/C/Users/Ana"));
        Assert.IsFalse(TimelinePath.IsInside("/C/Users/anabel", "/C/Users/ana"));
    }
}

[TestClass]
public class TimelineLabelTests
{
    [TestMethod]
    [DataRow(1)]
    [DataRow(90)]
    [DataRow(2000)]
    public void Labels_never_crowd_or_overflow(int count)
    {
        var snapshots = Enumerable.Range(0, count).Select(i => new Agent.Snapshot($"{i}", At(count - i), false)).ToList();
        const double width = 800, label = 80;
        var step = count > 1 ? width / (count - 1) : 0;
        var places = TimelineLabels.Pick(snapshots, Now, width, label).Select(item => item.Index * step).ToList();
        Assert.IsTrue(places.All(at => at is >= label / 2 and <= width - label / 2));
        Assert.IsTrue(places.Zip(places.Skip(1)).All(pair => pair.Second - pair.First >= label));
        if (count > 24) Assert.IsNotEmpty(places);
    }
}
