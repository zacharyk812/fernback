using System.Globalization;

namespace Fernback.Core.Models;

public static class Format
{
    private static readonly string[] Units = ["KB", "MB", "GB", "TB", "PB"];

    /// <summary>Sizes the way File Explorer shows them: 1,024-based, three digits.</summary>
    public static string Size(long? bytes)
    {
        if (bytes is not { } size) return "";
        if (size < 1024) return size == 1 ? "1 byte" : $"{size} bytes";
        var value = (double)size;
        var unit = -1;
        while (value >= 1000 && unit < Units.Length - 1)
        {
            value /= 1024;
            unit++;
        }
        var digits = value < 10 ? 2 : value < 100 ? 1 : 0;
        return $"{Math.Round(value, digits, MidpointRounding.ToZero).ToString("0.##", CultureInfo.CurrentCulture)} {Units[unit]}";
    }

    public static string Moment(long time, DateTimeOffset now)
    {
        var at = Local(time);
        return $"{Day(at, now)} at {at.ToString("t", CultureInfo.CurrentCulture)}";
    }

    public static string Day(DateTimeOffset at, DateTimeOffset now)
    {
        var days = (now.Date - at.Date).Days;
        return days switch
        {
            0 => "Today",
            1 => "Yesterday",
            -1 => "Tomorrow",
            > 1 and < 7 => at.ToString("dddd", CultureInfo.CurrentCulture),
            _ => Date(at, now),
        };
    }

    /// <summary>For the middle of a sentence: "today at 3:12 PM".</summary>
    public static string MomentInText(long time, DateTimeOffset now)
    {
        var text = Moment(time, now);
        return text.StartsWith("To", StringComparison.Ordinal) || text.StartsWith("Yes", StringComparison.Ordinal)
            ? char.ToLowerInvariant(text[0]) + text[1..]
            : text;
    }

    public static string Ago(long time, DateTimeOffset now)
    {
        var minutes = (now.ToUnixTimeSeconds() - time) / 60;
        return minutes switch
        {
            < 1 => "just now",
            < 7 * 24 * 60 => $"{Length(minutes)} ago",
            _ => Day(Local(time), now),
        };
    }

    public static string Ahead(long time, DateTimeOffset now)
    {
        var minutes = (time - now.ToUnixTimeSeconds()) / 60;
        return minutes < 1 ? "soon" : $"in {Length(minutes)}";
    }

    private static string Length(long minutes) => minutes switch
    {
        < 60 => Count(minutes, "minute", "minutes"),
        < 24 * 60 => Count(minutes / 60, "hour", "hours"),
        _ => Count(minutes / (24 * 60), "day", "days"),
    };

    /// <summary>The time if it's today, or else the day.</summary>
    public static string Brief(long time, DateTimeOffset now)
    {
        var at = Local(time);
        return at.Date == now.Date ? at.ToString("t", CultureInfo.CurrentCulture) : Date(at, now);
    }

    // In January, a date from last month needs no year. Only one that could be mistaken for a newer date does.
    private static string Date(DateTimeOffset at, DateTimeOffset now) =>
        at.ToString(Math.Abs((now.Date - at.Date).Days) > 330 ? "MMM d, yyyy" : "MMM d", CultureInfo.CurrentCulture);

    public static string FullDate(long time) => Local(time).ToString("f", CultureInfo.CurrentCulture);

    /// <summary>A short date and time for list columns.</summary>
    public static string ColumnDate(long? time) =>
        time is { } value ? Local(value).ToString("g", CultureInfo.CurrentCulture) : "";

    public static DateTimeOffset Local(long time) => DateTimeOffset.FromUnixTimeSeconds(time).ToLocalTime();

    /// <summary>How many columns to show cards in, without leaving one alone in the last row if possible.</summary>
    public static int Columns(int count, int room)
    {
        var columns = Math.Clamp(room, 1, Math.Max(1, count));
        return columns > 2 && count % columns == 1 && count % (columns - 1) != 1 ? columns - 1 : columns;
    }

    public static string Count(long count, string one, string many) =>
        count == 1 ? $"1 {one}" : $"{count.ToString("N0", CultureInfo.CurrentCulture)} {many}";
}
