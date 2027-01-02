using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows.Automation;

namespace Fernback.App.Smoke;

/// <summary>Drives the app through UI Automation, the way Narrator does.</summary>
internal sealed partial class AppWindow : IDisposable
{
    private const int Patience = 20; // Seconds.

    private readonly Process _process;
    private readonly string _folder;
    private readonly AutomationElement _window;
    private readonly nint _handle;

    public AppWindow(string exe, string arguments, string folder, bool asStandardUser = false)
        : this(asStandardUser ? StandardUser.Start(exe, arguments) : Process.Start(new ProcessStartInfo(exe, arguments) { RedirectStandardError = true })!, folder, readsErrors: !asStandardUser)
    {
    }

    /// <summary>Uses an app that's already running.</summary>
    public AppWindow(Process process, string folder, bool readsErrors = false)
    {
        (_process, _folder) = (process, folder);
        if (readsErrors)
        {
            _process.ErrorDataReceived += (_, args) => { if (args.Data is { } line) Console.WriteLine($"  {line}"); };
            _process.BeginErrorReadLine();
        }
        _window = Wait("the window", () => AutomationElement.RootElement.FindFirst(TreeScope.Children, new AndCondition(
            new PropertyCondition(AutomationElement.ProcessIdProperty, _process.Id),
            new PropertyCondition(AutomationElement.ControlTypeProperty, ControlType.Window))));
        _handle = _window.Current.NativeWindowHandle;
    }

    public List<string> Problems { get; } = [];

    public AutomationElement Find(string name, ControlType? type = null, int patience = Patience) => Wait($"“{name}”", () => TryFind(name, type), patience);

    public AutomationElement? TryFind(string name, ControlType? type = null)
    {
        Condition condition = new PropertyCondition(AutomationElement.NameProperty, name);
        if (type is not null) condition = new AndCondition(condition, new PropertyCondition(AutomationElement.ControlTypeProperty, type));
        return _window.FindFirst(TreeScope.Descendants, condition);
    }

    public AutomationElement FindStartingWith(string name, ControlType type) => Wait($"“{name}…”", () =>
        _window.FindAll(TreeScope.Descendants, new PropertyCondition(AutomationElement.ControlTypeProperty, type))
            .Cast<AutomationElement>().FirstOrDefault(element => element.Current.Name.StartsWith(name, StringComparison.Ordinal)));

    public AutomationElement FindEndingWith(string name, ControlType type) => Wait($"“…{name}”", () =>
        _window.FindAll(TreeScope.Descendants, new PropertyCondition(AutomationElement.ControlTypeProperty, type))
            .Cast<AutomationElement>().FirstOrDefault(element => element.Current.Name.EndsWith(name, StringComparison.Ordinal)));

    /// <summary>Finds yesterday in the calendar: the day before the one named “31, today”.</summary>
    public AutomationElement FindYesterday() => Wait("yesterday in the calendar", () =>
    {
        var days = _window.FindAll(TreeScope.Descendants, new PropertyCondition(AutomationElement.ControlTypeProperty, ControlType.DataItem)).Cast<AutomationElement>().ToArray();
        var today = Array.FindIndex(days, day => day.Current.Name.Contains("today", StringComparison.Ordinal));
        return today < 1 ? null : days[today - 1];
    });

    /// <summary>Checks which commands can be used.</summary>
    public void ExpectButton(string name, bool isEnabled) =>
        Wait($"“{name}” to be {(isEnabled ? "on" : "off")}", () => TryFind(name, ControlType.Button) is { } button && button.Current.IsEnabled == isEnabled ? button : null);

    public void ChooseFromMenu(string name) => Invoke(Find(name, ControlType.MenuItem));

    /// <summary>Types a folder into Windows' own folder picker and accepts it.</summary>
    public void PickFolder(string title, string folder, string button, string picture)
    {
        var named = new AndCondition(new PropertyCondition(AutomationElement.ControlTypeProperty, ControlType.Window), new PropertyCondition(AutomationElement.NameProperty, title));
        var picker = Wait($"the folder picker “{title}”", () => _window.FindFirst(TreeScope.Descendants, named) ?? AutomationElement.RootElement.FindFirst(TreeScope.Children, named));
        var box = Wait("the folder box", () => picker.FindFirst(TreeScope.Descendants, new AndCondition(
            new PropertyCondition(AutomationElement.ControlTypeProperty, ControlType.Edit), new PropertyCondition(AutomationElement.AutomationIdProperty, "1152"))));
        ((ValuePattern)box.GetCurrentPattern(ValuePattern.Pattern)).SetValue(folder);
        TakeScreen(picture);
        Invoke(Wait($"“{button}”", () => picker.FindFirst(TreeScope.Descendants, new AndCondition(
            new PropertyCondition(AutomationElement.ControlTypeProperty, ControlType.Button), new PropertyCondition(AutomationElement.NameProperty, button)))));
    }

    /// <summary>Saves the whole screen without bringing the app to the front.</summary>
    public void TakeScreen(string name)
    {
        Thread.Sleep(900);
        Save(name, System.Windows.Forms.Screen.PrimaryScreen!.Bounds);
    }

    public void CloseNotices()
    {
        while (_window.FindFirst(TreeScope.Descendants, new PropertyCondition(AutomationElement.AutomationIdProperty, "CloseButton")) is { } button)
        {
            Invoke(button);
            Settle();
        }
    }

    /// <summary>Checks which navigation pane item is selected, or that none is.</summary>
    public void ExpectSelected(string? name)
    {
        var pane = Wait("the pane", () => _window.FindFirst(TreeScope.Descendants, new PropertyCondition(AutomationElement.AutomationIdProperty, "Navigation")));
        string? selected = null;
        try
        {
            Wait($"“{name}” selected", () =>
            {
                selected = pane.FindAll(TreeScope.Descendants, new PropertyCondition(AutomationElement.ClassNameProperty, "Microsoft.UI.Xaml.Controls.NavigationViewItem"))
                    .Cast<AutomationElement>().FirstOrDefault(item => ((SelectionItemPattern)item.GetCurrentPattern(SelectionItemPattern.Pattern)).Current.IsSelected)?.Current.Name;
                return (name is null ? selected is null : selected?.StartsWith(name, StringComparison.Ordinal) == true) ? this : null;
            }, patience: 5);
        }
        catch (TimeoutException)
        {
            throw new TimeoutException($"“{name}” should be selected in the pane, not “{selected}”.");
        }
    }

    public void ExpectFocus(string name) => Wait($"focus on “{name}”", () => TryFind(name) is { Current.HasKeyboardFocus: true } element ? element : null);

    public static void Invoke(AutomationElement element) => ((InvokePattern)element.GetCurrentPattern(InvokePattern.Pattern)).Invoke();

    public static void Select(AutomationElement element) => ((SelectionItemPattern)element.GetCurrentPattern(SelectionItemPattern.Pattern)).Select();

    public void Click(string name) =>
        ((InvokePattern)Wait($"“{name}” to be ready", () => TryFind(name, ControlType.Button) is { Current.IsEnabled: true } button ? button : null)
            .GetCurrentPattern(InvokePattern.Pattern)).Invoke();

    /// <summary>Clicks the box until it has focus, since the page may still be scrolling.</summary>
    public void TypeInto(string name, string keys)
    {
        Wait($"focus in “{name}”", () =>
        {
            var box = Find(name, ControlType.Edit);
            Desktop.Click(box);
            return box.Current.HasKeyboardFocus ? box : null;
        });
        Type(keys);
    }

    public void Type(string keys)
    {
        SetForegroundWindow(_window.Current.NativeWindowHandle);
        Settle();
        System.Windows.Forms.SendKeys.SendWait(keys);
        Settle();
    }

    /// <summary>Saves a picture, and checks that Narrator can name everything the keyboard can reach.</summary>
    public void Capture(string name, bool wholeScreen = false, Action? before = null)
    {
        SetForegroundWindow(_window.Current.NativeWindowHandle);
        before?.Invoke();
        Thread.Sleep(900);
        foreach (AutomationElement element in _window.FindAll(TreeScope.Descendants, new PropertyCondition(AutomationElement.IsKeyboardFocusableProperty, true)))
        {
            var info = element.Current;
            if (string.IsNullOrWhiteSpace(info.Name) && info.ControlType != ControlType.Pane && info.ControlType != ControlType.Window)
                Problems.Add($"{name}: a {info.ControlType.ProgrammaticName} (“{info.AutomationId}”, {info.ClassName}) has no name");
        }

        Save(name, wholeScreen ? System.Windows.Forms.Screen.PrimaryScreen!.Bounds : Bounds());
    }

    private void Save(string name, Rectangle area)
    {
        using var picture = new Bitmap(area.Width, area.Height);
        using (var graphics = Graphics.FromImage(picture)) graphics.CopyFromScreen(area.Location, Point.Empty, area.Size);
        picture.Save(Path.Combine(_folder, $"{name}.png"), ImageFormat.Png);
        Console.WriteLine($"  {name}");
    }

    /// <summary>Saves the window by itself, even if something covers it.</summary>
    public void CaptureAlone(string name)
    {
        const uint renderFullContent = 2;
        Thread.Sleep(900);
        GetWindowRect(_handle, out var outer);
        var visible = Bounds();
        using var whole = new Bitmap(outer.Right - outer.Left, outer.Bottom - outer.Top, PixelFormat.Format32bppRgb);
        using (var graphics = Graphics.FromImage(whole))
        {
            var context = graphics.GetHdc();
            PrintWindow(_handle, context, renderFullContent);
            graphics.ReleaseHdc(context);
        }
        visible.Offset(-outer.Left, -outer.Top);
        visible.Intersect(new Rectangle(Point.Empty, whole.Size));
        using var picture = whole.Clone(visible, whole.PixelFormat);
        picture.Save(Path.Combine(_folder, $"{name}.png"), ImageFormat.Png);
        Console.WriteLine($"  {name} {picture.Width}x{picture.Height}");
    }

    /// <summary>Sizes the part you can see, without the invisible edges, in effective pixels.</summary>
    public void ResizeVisible(int width, int height)
    {
        const uint noZOrderOrLimit = 4 | 0x400; // Windows would otherwise keep it as small as the screen.
        GetWindowRect(_handle, out var outer);
        var visible = Bounds();
        var scale = GetDpiForWindow(_handle) / 96.0;
        SetWindowPos(_handle, 0, 0, 0,
            (int)(width * scale) + outer.Right - outer.Left - visible.Width,
            (int)(height * scale) + outer.Bottom - outer.Top - visible.Height, noZOrderOrLimit);
        Settle();
    }

    public void TogglePane() =>
        ((InvokePattern)Wait("the pane button", () => _window.FindFirst(TreeScope.Descendants, new PropertyCondition(AutomationElement.AutomationIdProperty, "PART_PaneToggleButton")))
            .GetCurrentPattern(InvokePattern.Pattern)).Invoke();

    public void ScrollToEnd() => ScrollTo(100);

    public void ScrollTo(double percent)
    {
        foreach (AutomationElement element in _window.FindAll(TreeScope.Descendants, new PropertyCondition(AutomationElement.IsScrollPatternAvailableProperty, true)))
        {
            var scroll = (ScrollPattern)element.GetCurrentPattern(ScrollPattern.Pattern);
            if (scroll.Current.VerticallyScrollable) scroll.SetScrollPercent(ScrollPattern.NoScroll, percent);
        }
    }

    public void Resize(int width, int height)
    {
        ((TransformPattern)_window.GetCurrentPattern(TransformPattern.Pattern)).Resize(width, height);
        Thread.Sleep(1000); // The navigation pane may slide open or closed.
    }

    public bool IsVisible => IsWindowVisible(_handle);

    public void CloseWindow()
    {
        ((WindowPattern)_window.GetCurrentPattern(WindowPattern.Pattern)).Close();
        Settle();
    }

    public static void Settle() => Thread.Sleep(400);

    public void Dispose()
    {
        if (!_process.HasExited) _process.Kill();
        _process.WaitForExit();
        _process.Dispose();
    }

    private T Wait<T>(string what, Func<T?> find, int patience = Patience) where T : class
    {
        var clock = Stopwatch.StartNew();
        while (clock.Elapsed.TotalSeconds < patience)
        {
            if (_process.HasExited) throw new InvalidOperationException($"The app stopped while waiting for {what}.");
            try
            {
                if (find() is { } found) return found;
            }
            catch (ElementNotAvailableException)
            {
                // The page changed while looking.
            }
            Thread.Sleep(100);
        }
        throw new TimeoutException($"Couldn't find {what}.");
    }

    private unsafe Rectangle Bounds()
    {
        const int extendedFrameBounds = 9;
        int* edges = stackalloc int[4];
        Marshal.ThrowExceptionForHR(DwmGetWindowAttribute(_window.Current.NativeWindowHandle, extendedFrameBounds, edges, 16));
        return Rectangle.FromLTRB(edges[0], edges[1], edges[2], edges[3]);
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Edges
    {
        public int Left, Top, Right, Bottom;
    }

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool GetWindowRect(nint window, out Edges edges);

    [LibraryImport("user32.dll")]
    private static partial uint GetDpiForWindow(nint window);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SetWindowPos(nint window, nint after, int x, int y, int width, int height, uint flags);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool PrintWindow(nint window, nint context, uint flags);

    [LibraryImport("dwmapi.dll")]
    private static unsafe partial int DwmGetWindowAttribute(nint window, int attribute, int* value, int size);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool IsWindowVisible(nint window);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SetForegroundWindow(nint window);
}
