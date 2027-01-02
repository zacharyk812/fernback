using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Automation;

namespace Fernback.App.Smoke;

/// <summary>Opens the parts of Windows where Fernback also shows up.</summary>
internal static partial class Desktop
{
    private const uint LeftDown = 2, LeftUp = 4, RightDown = 8, RightUp = 16;

    /// <summary>Measures in real pixels, even after the scale changes.</summary>
    public static void UseRealPixels() => SetProcessDpiAwarenessContext(-4);

    /// <summary>Tells the taskbar and running apps that the light or dark setting changed.</summary>
    public static void AnnounceTheme()
    {
        const nint everyone = 0xFFFF;
        const uint settingChange = 0x1A, skipHung = 2;
        SendMessageTimeout(everyone, settingChange, 0, "ImmersiveColorSet", skipHung, 1000, out _);
        Thread.Sleep(1500);
    }

    public static void OpenNotifications()
    {
        Process.Start(new ProcessStartInfo("ms-actioncenter:") { UseShellExecute = true })?.Dispose();
        Thread.Sleep(2000);
    }

    public static void PressEscape() => PressKeys("{ESC}");

    public static void PressKeys(string keys)
    {
        System.Windows.Forms.SendKeys.SendWait(keys);
        Thread.Sleep(500);
    }

    /// <summary>Waits for something in a window of another program, such as the installer.</summary>
    public static AutomationElement FindIn(string window, string name, ControlType type)
    {
        var clock = Stopwatch.StartNew();
        string[] seen = [];
        while (clock.Elapsed.TotalSeconds < 60)
        {
            Thread.Sleep(300);
            try
            {
                var top = AutomationElement.RootElement.FindAll(TreeScope.Children, Condition.TrueCondition).Cast<AutomationElement>().FirstOrDefault(each => each.Current.Name.StartsWith(window, StringComparison.Ordinal));
                if (top is null) continue;
                var all = top.FindAll(TreeScope.Descendants, new PropertyCondition(AutomationElement.ControlTypeProperty, type)).Cast<AutomationElement>().ToArray();
                seen = [.. all.Select(each => each.Current.Name)];
                if (all.FirstOrDefault(each => each.Current.Name.Replace("&", "", StringComparison.Ordinal).StartsWith(name, StringComparison.Ordinal)) is { } found) return found;
            }
            catch (ElementNotAvailableException)
            {
            }
        }
        throw new TimeoutException($"Couldn't find “{name}” in {window}. It has “{string.Join("”, “", seen)}”.");
    }

    public static void TakePicture(string file)
    {
        Thread.Sleep(900);
        var area = System.Windows.Forms.Screen.PrimaryScreen!.Bounds;
        using var picture = new System.Drawing.Bitmap(area.Width, area.Height);
        using (var graphics = System.Drawing.Graphics.FromImage(picture)) graphics.CopyFromScreen(area.Location, System.Drawing.Point.Empty, area.Size);
        picture.Save(file, System.Drawing.Imaging.ImageFormat.Png);
    }

    /// <summary>Windows hides its notification panel from UI Automation, so look where it stores what the panel lists.</summary>
    public static bool HasNotification(string text)
    {
        var folder = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), @"Microsoft\Windows\Notifications");
        return Directory.EnumerateFiles(folder, "wpndatabase.db*").Any(file =>
        {
            using var stream = new FileStream(file, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            using var copy = new MemoryStream();
            stream.CopyTo(copy);
            return copy.GetBuffer().AsSpan(0, (int)copy.Length).IndexOf(Encoding.UTF8.GetBytes(text)) >= 0;
        });
    }

    public static void OpenTrayMenu(string name) => ClickTray(name, RightDown, RightUp);

    public static void ClickTray(string name) => ClickTray(name, LeftDown, LeftUp);

    private static void ClickTray(string name, uint down, uint up)
    {
        var icon = FindIcon(name);
        if (icon is null && Find(element => element.Current.Name == "Show Hidden Icons") is { } more)
        {
            ((InvokePattern)more.GetCurrentPattern(InvokePattern.Pattern)).Invoke();
            Thread.Sleep(1000);
            icon = FindIcon(name);
        }
        if (icon is null) throw new TimeoutException("Couldn't find the notification area icon.");
        Click(icon, down, up);
    }

    /// <summary>Clicks with the mouse, which leaves no keyboard focus rectangle, and moves out of the way.</summary>
    public static void Click(AutomationElement element)
    {
        Click(element, LeftDown, LeftUp);
        SetCursorPos(0, 0);
    }

    public static void RightClick(AutomationElement element) => Click(element, RightDown, RightUp);

    public static void ControlClick(AutomationElement element)
    {
        const byte control = 0x11;
        const uint release = 2;
        KeyEvent(control, 0, 0, 0);
        Click(element);
        KeyEvent(control, 0, release, 0);
    }

    /// <summary>Waits for a File Explorer window, checks what's selected in it, and closes it.</summary>
    public static void ExpectInExplorer(string folder, string prefix, int count, Action look)
    {
        var clock = Stopwatch.StartNew();
        var seen = "nothing";
        while (clock.Elapsed.TotalSeconds < 30)
        {
            Thread.Sleep(500);
            AutomationElement[] windows = [.. AutomationElement.RootElement.FindAll(TreeScope.Children, new PropertyCondition(AutomationElement.ClassNameProperty, "CabinetWClass"))
                .Cast<AutomationElement>().Where(window => window.Current.Name.Contains(folder, StringComparison.Ordinal))];
            if (windows.Length > 1) throw new InvalidOperationException($"File Explorer opened {windows.Length} windows for {folder}.");
            if (windows is not [var window]) continue;
            string[] selected = [.. window.FindAll(TreeScope.Descendants, new AndCondition(
                    new PropertyCondition(AutomationElement.IsSelectionItemPatternAvailableProperty, true),
                    new PropertyCondition(SelectionItemPattern.IsSelectedProperty, true)))
                .Cast<AutomationElement>().Select(item => item.Current.Name)];
            seen = string.Join(", ", selected);
            if (selected.Count(name => name.StartsWith(prefix, StringComparison.Ordinal)) != count) continue;
            look();
            ((WindowPattern)window.GetCurrentPattern(WindowPattern.Pattern)).Close();
            return;
        }
        look();
        throw new TimeoutException($"File Explorer didn't select {count} items in {folder}, but {seen}.");
    }

    private static void Click(AutomationElement element, uint down, uint up)
    {
        var area = element.Current.BoundingRectangle;
        SetCursorPos((int)(area.X + area.Width / 2), (int)(area.Y + area.Height / 2));
        Thread.Sleep(300);
        MouseEvent(down, 0, 0, 0, 0);
        MouseEvent(up, 0, 0, 0, 0);
        Thread.Sleep(700);
    }

    private static AutomationElement? FindIcon(string name) => Find(element => element.Current.Name.StartsWith(name, StringComparison.Ordinal));

    private static AutomationElement? Find(Func<AutomationElement, bool> matches)
    {
        string[] windows = ["Shell_TrayWnd", "TopLevelWindowForOverflowXamlIsland"];
        return windows
            .Select(type => AutomationElement.RootElement.FindFirst(TreeScope.Children, new PropertyCondition(AutomationElement.ClassNameProperty, type)))
            .OfType<AutomationElement>()
            .SelectMany(window => window.FindAll(TreeScope.Descendants, new PropertyCondition(AutomationElement.ControlTypeProperty, ControlType.Button)).Cast<AutomationElement>())
            .FirstOrDefault(matches);
    }

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SetProcessDpiAwarenessContext(nint context);

    [LibraryImport("user32.dll", EntryPoint = "SendMessageTimeoutW", StringMarshalling = StringMarshalling.Utf16)]
    private static partial nint SendMessageTimeout(nint window, uint message, nint wParam, string lParam, uint flags, uint milliseconds, out nint result);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SetCursorPos(int x, int y);

    [LibraryImport("user32.dll", EntryPoint = "keybd_event")]
    private static partial void KeyEvent(byte key, byte scan, uint flags, nuint extra);

    [LibraryImport("user32.dll", EntryPoint = "mouse_event")]
    private static partial void MouseEvent(uint flags, int x, int y, uint data, nuint extra);
}
