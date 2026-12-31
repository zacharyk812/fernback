using System.Runtime.InteropServices;

namespace Fernback.App.Windowing;

/// <summary>The documented Win32 calls behind the notification area icon and File Explorer.</summary>
internal static unsafe partial class Native
{
    public const uint NimAdd = 0, NimModify = 1, NimDelete = 2, NimSetVersion = 4;
    public const uint NifMessage = 1, NifIcon = 2, NifTip = 4, NifShowTip = 0x80;
    public const uint NotifyIconVersion4 = 4;
    public const uint WmApp = 0x8000, WmSettingChange = 0x1A, WmContextMenu = 0x7B, WmDpiChanged = 0x2E0, NinSelect = 0x400, NinKeySelect = 0x401;
    public const uint MfString = 0, MfGrayed = 1, MfSeparator = 0x800;
    public const uint TpmRightButton = 2, TpmReturnCommand = 0x100;
    public const uint ImageIcon = 1, LoadFromFile = 0x10;
    public const int SmallIconWidth = 49;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct NotifyIconData
    {
        public uint Size;
        public nint Window;
        public uint Id;
        public uint Flags;
        public uint CallbackMessage;
        public nint Icon;
        public fixed char Tip[128];
        public uint State;
        public uint StateMask;
        public fixed char Info[256];
        public uint Version;
        public fixed char InfoTitle[64];
        public uint InfoFlags;
        public Guid Guid;
        public nint BalloonIcon;
    }

    [LibraryImport("shell32.dll", EntryPoint = "Shell_NotifyIconW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool NotifyIcon(uint message, NotifyIconData* data);

    [LibraryImport("comctl32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool SetWindowSubclass(nint window, delegate* unmanaged<nint, uint, nint, nint, nuint, nint, nint> procedure, nuint id, nint data);

    [LibraryImport("comctl32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool RemoveWindowSubclass(nint window, delegate* unmanaged<nint, uint, nint, nint, nuint, nint, nint> procedure, nuint id);

    [LibraryImport("comctl32.dll")]
    public static partial nint DefSubclassProc(nint window, uint message, nint wParam, nint lParam);

    [LibraryImport("user32.dll", EntryPoint = "RegisterWindowMessageW", StringMarshalling = StringMarshalling.Utf16)]
    public static partial uint RegisterWindowMessage(string name);

    [LibraryImport("user32.dll", EntryPoint = "LoadImageW", StringMarshalling = StringMarshalling.Utf16)]
    public static partial nint LoadImage(nint module, string name, uint type, int width, int height, uint flags);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool DestroyIcon(nint icon);

    [LibraryImport("user32.dll")]
    public static partial uint GetDpiForWindow(nint window);

    [LibraryImport("user32.dll")]
    public static partial int GetSystemMetricsForDpi(int index, uint dpi);

    [LibraryImport("user32.dll")]
    public static partial nint CreatePopupMenu();

    [LibraryImport("user32.dll", EntryPoint = "AppendMenuW", StringMarshalling = StringMarshalling.Utf16)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool AppendMenu(nint menu, uint flags, nuint id, string? text);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool SetMenuDefaultItem(nint menu, uint item, uint byPosition);

    [LibraryImport("user32.dll")]
    public static partial int TrackPopupMenuEx(nint menu, uint flags, int x, int y, nint window, nint area);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool DestroyMenu(nint menu);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static partial bool SetForegroundWindow(nint window);

    /// <summary>Opens a folder in File Explorer and selects some of what's in it.</summary>
    public static void ShowInFolder(string folder, IReadOnlyList<string> paths)
    {
        nint[] items = [.. paths.Prepend(folder).Select(path => ParseDisplayName(path, 0, out var item, 0, out _) == 0 ? item : 0)];
        nint[] children = [.. items.Skip(1).Where(item => item != 0).Select(FindLastId)];
        if (items[0] != 0) _ = OpenFolderAndSelectItems(items[0], (uint)children.Length, children, 0);
        foreach (var item in items) FreeId(item); // It ignores 0.
    }

    [LibraryImport("shell32.dll", EntryPoint = "SHParseDisplayName", StringMarshalling = StringMarshalling.Utf16)]
    private static partial int ParseDisplayName(string name, nint context, out nint item, uint attributesToAsk, out uint attributes);

    [LibraryImport("shell32.dll", EntryPoint = "SHOpenFolderAndSelectItems")]
    private static partial int OpenFolderAndSelectItems(nint folder, uint count, nint[] items, uint flags);

    [LibraryImport("shell32.dll", EntryPoint = "ILFindLastID")]
    private static partial nint FindLastId(nint item);

    [LibraryImport("shell32.dll", EntryPoint = "ILFree")]
    private static partial void FreeId(nint item);
}
