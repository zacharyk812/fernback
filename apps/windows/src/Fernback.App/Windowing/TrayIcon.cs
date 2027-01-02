using System.Runtime.InteropServices;
using Fernback.Core.Models;
using Microsoft.UI.Xaml;
using Microsoft.Win32;
using WinRT.Interop;

namespace Fernback.App.Windowing;

/// <summary>The notification area icon. WinUI has no control for this, so it uses Shell_NotifyIcon directly.</summary>
internal sealed unsafe class TrayIcon : IDisposable
{
    private const uint IconMessage = Native.WmApp + 1;
    private const nuint OpenCommand = 1, BackUpCommand = 2, SettingsCommand = 3, QuitCommand = 4;

    private readonly nint _hwnd;
    private readonly MainWindow _window;
    private readonly Session _session;
    private readonly Action _quit;
    private readonly GCHandle _self;
    private readonly uint _taskbarCreated = Native.RegisterWindowMessage("TaskbarCreated");
    private nint _icon;
    private (string File, string Tip) _shown;

    public TrayIcon(MainWindow window, Session session, Action quit)
    {
        (_window, _session, _quit) = (window, session, quit);
        _hwnd = WindowNative.GetWindowHandle((Window)window);
        _self = GCHandle.Alloc(this);
        Native.SetWindowSubclass(_hwnd, &OnMessage, 1, GCHandle.ToIntPtr(_self));
        Add();
        _session.Changed += Update;
    }

    public bool IsShown { get; private set; }

    public void Dispose()
    {
        _session.Changed -= Update;
        var data = NewData();
        Native.NotifyIcon(Native.NimDelete, &data);
        Native.RemoveWindowSubclass(_hwnd, &OnMessage, 1);
        if (_icon != 0) Native.DestroyIcon(_icon);
        _self.Free();
    }

    private void Add()
    {
        _shown = Look();
        IsShown = Send(Native.NimAdd);
        var data = NewData();
        data.Version = Native.NotifyIconVersion4;
        Native.NotifyIcon(Native.NimSetVersion, &data);
    }

    private void Update()
    {
        var look = Look();
        if (look == _shown) return;
        _shown = look;
        Send(Native.NimModify);
    }

    private (string File, string Tip) Look()
    {
        var summary = _session.Summary;
        var file = summary.Level switch
        {
            Level.Attention => "TrayAttention",
            Level.Offline or Level.Neutral => "TrayOff",
            _ => "Tray",
        };
        var tip = $"Fernback{(_session.Agent.IsDemo ? " demo" : "")}\n{summary.Title}\n{summary.Tip}";
        return ($"{file}{(IsTaskbarLight() ? "Light" : "Dark")}.ico", tip.Length > 127 ? tip[..126] + "…" : tip);
    }

    // The taskbar has its own light and dark setting, which only the registry tells.
    private static bool IsTaskbarLight() =>
        Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme", 0) is 1;

    private bool Send(uint message)
    {
        var size = Native.GetSystemMetricsForDpi(Native.SmallIconWidth, Native.GetDpiForWindow(_hwnd));
        var icon = Native.LoadImage(0, Path.Combine(AppContext.BaseDirectory, "Assets", _shown.File), Native.ImageIcon, size, size, Native.LoadFromFile);
        var data = NewData();
        data.Flags = Native.NifMessage | Native.NifIcon | Native.NifTip | Native.NifShowTip;
        data.CallbackMessage = IconMessage;
        data.Icon = icon;
        _shown.Tip.AsSpan().CopyTo(new Span<char>(data.Tip, 127));
        var worked = Native.NotifyIcon(message, &data);
        if (_icon != 0) Native.DestroyIcon(_icon);
        _icon = icon;
        return worked;
    }

    private Native.NotifyIconData NewData() => new() { Size = (uint)sizeof(Native.NotifyIconData), Window = _hwnd, Id = 1 };

    private void ShowMenu(int x, int y)
    {
        var menu = Native.CreatePopupMenu();
        Native.AppendMenu(menu, Native.MfString | Native.MfGrayed, 0, _session.Summary.Title);
        Native.AppendMenu(menu, Native.MfSeparator, 0, null);
        Native.AppendMenu(menu, Native.MfString, OpenCommand, "&Open Fernback");
        Native.SetMenuDefaultItem(menu, (uint)OpenCommand, 0);
        if (_session.Status is { IsSetUp: true } status)
            Native.AppendMenu(menu, Native.MfString | (StatusSummary.CanBackUp(status) ? 0 : Native.MfGrayed), BackUpCommand, "&Back up now");
        if (_session.Status is { IsSetUp: true }) Native.AppendMenu(menu, Native.MfString, SettingsCommand, "&Settings");
        Native.AppendMenu(menu, Native.MfSeparator, 0, null);
        Native.AppendMenu(menu, Native.MfString, QuitCommand, "&Quit Fernback…");

        Native.SetForegroundWindow(_hwnd); // Without this, clicking elsewhere doesn't close the menu.
        var command = Native.TrackPopupMenuEx(menu, Native.TpmReturnCommand | Native.TpmRightButton, x, y, _hwnd, 0);
        Native.DestroyMenu(menu);
        Run((nuint)command);
    }

    private void Run(nuint command) => _window.DispatcherQueue.TryEnqueue(() =>
    {
        switch (command)
        {
            case OpenCommand: _window.BringToFront(); break;
            case BackUpCommand: _ = _session.BackUpAsync(); break;
            case SettingsCommand:
                _window.BringToFront();
                _window.OpenSettings();
                break;
            case QuitCommand: _quit(); break;
        }
    });

    private void OnIconEvent(uint what, int x, int y)
    {
        if (what is Native.NinSelect or Native.NinKeySelect) Run(OpenCommand);
        else if (what == Native.WmContextMenu) ShowMenu(x, y);
    }

    [UnmanagedCallersOnly]
    private static nint OnMessage(nint window, uint message, nint wParam, nint lParam, nuint id, nint data)
    {
        if (GCHandle.FromIntPtr(data).Target is TrayIcon tray)
        {
            if (message == IconMessage) tray.OnIconEvent((uint)(lParam & 0xFFFF), (short)(wParam & 0xFFFF), (short)((wParam >> 16) & 0xFFFF));
            else if (message == tray._taskbarCreated) tray.Add(); // Explorer restarted.
            else if (message == Native.WmSettingChange) tray.Update();
            else if (message == Native.WmDpiChanged) tray.Send(Native.NimModify);
        }
        return Native.DefSubclassProc(window, message, wParam, lParam);
    }
}
