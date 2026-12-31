using Fernback.Core.Agent;

namespace Fernback.Core.Demo;

/// <summary>A made-up file: when it changed, and how big it was each time.</summary>
internal sealed record DemoFile(string Path, (double HoursAgo, long Size)[] Edits, double? DeletedHoursAgo = null);

internal static class DemoFiles
{
    public static IReadOnlyList<string> Sources { get; } =
        [@"C:\Users\Ana\Desktop", @"C:\Users\Ana\Documents", @"C:\Users\Ana\Pictures", @"C:\Users\Ana\Projects"];

    private const string Home = "/C/Users/Ana";
    private const long KB = 1024;
    private const long MB = 1024 * KB;
    private const double Day = 24;

    public static IReadOnlyList<DemoFile> All { get; } =
    [
        new($"{Home}/Desktop/To do.txt", [(60 * Day, 412), (9 * Day, 690), (1 * Day, 874), (2.4, 901)]),
        new($"{Home}/Desktop/Trip ideas.docx", [(34 * Day, 28 * KB), (12 * Day, 41 * KB)]),
        new($"{Home}/Desktop/Screenshot 2.png", [(5 * Day, 842 * KB)], 1.2 * Day),

        new($"{Home}/Documents/Budget.xlsx", [(110 * Day, 31 * KB), (70 * Day, 38 * KB), (21 * Day, 44 * KB), (6 * Day, 47 * KB), (26, 48 * KB), (3.2, 49 * KB)]),
        new($"{Home}/Documents/Cover letter.docx", [(48 * Day, 22 * KB), (47 * Day, 24 * KB)]),
        new($"{Home}/Documents/Garden plan.pdf", [(95 * Day, 1_840 * KB)]),
        new($"{Home}/Documents/Lease agreement.pdf", [(130 * Day, 612 * KB)]),
        new($"{Home}/Documents/Meeting notes.docx", [(16 * Day, 19 * KB), (9 * Day, 26 * KB), (2 * Day, 33 * KB), (5.1, 35 * KB)]),
        new($"{Home}/Documents/Old address list.csv", [(120 * Day, 9 * KB)], 18 * Day),
        new($"{Home}/Documents/Recipes/Fern cake.docx", [(80 * Day, 18 * KB), (31 * Day, 21 * KB)]),
        new($"{Home}/Documents/Recipes/Flatbread.docx", [(77 * Day, 14 * KB)]),
        new($"{Home}/Documents/Recipes/Soup of the week.docx", [(28 * Day, 16 * KB), (8 * Day, 17 * KB)]),
        new($"{Home}/Documents/Taxes/2024 return.pdf", [(125 * Day, 2_210 * KB)]),
        new($"{Home}/Documents/Taxes/2025 return.pdf", [(40 * Day, 2_460 * KB)]),
        new($"{Home}/Documents/Taxes/Receipts.zip", [(41 * Day, 64 * MB), (15 * Day, 71 * MB)]),
        new($"{Home}/Documents/Thesis/Chapter 1.docx", [(90 * Day, 88 * KB), (52 * Day, 121 * KB), (11 * Day, 126 * KB)]),
        new($"{Home}/Documents/Thesis/Chapter 2.docx", [(45 * Day, 64 * KB), (20 * Day, 97 * KB), (4 * Day, 139 * KB), (7.5, 142 * KB)]),
        new($"{Home}/Documents/Thesis/Chapter 2 (old draft).docx", [(44 * Day, 61 * KB)], 3 * Day),
        new($"{Home}/Documents/Thesis/Sources.bib", [(88 * Day, 12 * KB), (13 * Day, 19 * KB)]),

        new($"{Home}/Pictures/2025/Coast/Cliffs.jpg", [(100 * Day, 6_240 * KB)]),
        new($"{Home}/Pictures/2025/Coast/Ferry.jpg", [(100 * Day, 5_870 * KB)]),
        new($"{Home}/Pictures/2025/Coast/Harbor at dusk.jpg", [(100 * Day, 7_015 * KB)]),
        new($"{Home}/Pictures/2025/Forest walk.mp4", [(62 * Day, 412 * MB)]),
        new($"{Home}/Pictures/Garden/First frond.jpg", [(24 * Day, 4_930 * KB)]),
        new($"{Home}/Pictures/Garden/Greenhouse.jpg", [(23 * Day, 5_120 * KB)]),
        new($"{Home}/Pictures/Profile photo.png", [(115 * Day, 1_120 * KB), (30 * Day, 980 * KB)]),

        new($"{Home}/Projects/Plant tracker/index.html", [(36 * Day, 6 * KB), (10 * Day, 8 * KB), (1.5, 9 * KB)]),
        new($"{Home}/Projects/Plant tracker/plants.json", [(36 * Day, 2 * KB), (5 * Day, 14 * KB), (1.5, 15 * KB)]),
        new($"{Home}/Projects/Plant tracker/README.md", [(36 * Day, 900), (10 * Day, 1_400)]),
        new($"{Home}/Projects/Plant tracker/style.css", [(35 * Day, 3 * KB), (10 * Day, 5 * KB)]),
        new($"{Home}/Projects/Weather station/firmware.zip", [(57 * Day, 18 * MB)], 22 * Day),
        new($"{Home}/Projects/Weather station/wiring.png", [(58 * Day, 640 * KB)], 22 * Day),
    ];

    /// <summary>Hourly for two days, daily for a month, then weekly, like the agent's cleanup leaves them.</summary>
    public static List<Snapshot> Snapshots(long latest)
    {
        const long hour = 60 * 60;
        const long day = 24 * hour;
        var times = Enumerable.Range(0, 48).Select(i => (latest - i * hour, i % 24 == 0))
            .Concat(Enumerable.Range(2, 28).Select(i => (latest - i * day, true)))
            .Concat(Enumerable.Range(5, 14).Select(i => (latest - i * 7 * day, true)));
        return [.. times.OrderBy(time => time.Item1).Select(time => New(time.Item1, time.Item2))];
    }

    public static Snapshot New(long time, bool isFull) => new($"demo{time:x}", time, isFull);
}
