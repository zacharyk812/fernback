using System.Runtime.InteropServices;

namespace Fernback.App.Smoke;

/// <summary>Makes the screen big and sharp for the website's pictures. Windows has no documented way to set the scale.</summary>
internal static unsafe partial class Display
{
    private static readonly int[] Scales = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500];

    public static void UseDoubleScale()
    {
        var best = new Mode { Size = (ushort)sizeof(Mode) };
        var mode = best;
        for (var i = 0; EnumDisplaySettings(null, i, &mode); i++)
            if (mode.Width <= 3840 && (long)mode.Width * mode.Height > (long)best.Width * best.Height) best = mode;
        const uint widthAndHeight = 0x80000 | 0x100000;
        best.Fields = widthAndHeight;
        Console.WriteLine($"  screen {best.Width}x{best.Height}, result {ChangeDisplaySettings(&best, 0)}");

        const uint activePaths = 2;
        uint pathCount, modeCount;
        if (GetDisplayConfigBufferSizes(activePaths, &pathCount, &modeCount) != 0 || pathCount == 0) return;
        var paths = new PathInfo[pathCount];
        var modes = new ModeInfo[modeCount];
        fixed (PathInfo* path = paths)
        fixed (ModeInfo* info = modes)
            if (QueryDisplayConfig(activePaths, &pathCount, path, &modeCount, info, 0) != 0) return;

        var get = new Scale { Type = -3, Size = 32, Adapter = paths[0].Adapter, Source = paths[0].Source };
        var got = DisplayConfigGetDeviceInfo(&get);
        var steps = Math.Min(Array.IndexOf(Scales, 200) + get.First, get.Third); // Both are counted from the recommended scale.
        var set = new Scale { Type = -4, Size = 24, Adapter = get.Adapter, Source = get.Source, First = steps };
        Console.WriteLine($"  scale range {get.First} to {get.Third}, result {got}; chose {steps}, result {DisplayConfigSetDeviceInfo(&set)}");
        Thread.Sleep(3000);
    }

    [StructLayout(LayoutKind.Explicit, Size = 220)]
    private struct Mode
    {
        [FieldOffset(68)] public ushort Size;
        [FieldOffset(72)] public uint Fields;
        [FieldOffset(172)] public uint Width;
        [FieldOffset(176)] public uint Height;
    }

    [StructLayout(LayoutKind.Explicit, Size = 72)]
    private struct PathInfo
    {
        [FieldOffset(0)] public Luid Adapter;
        [FieldOffset(8)] public uint Source;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Luid
    {
        public uint Low;
        public int High;
    }

    [StructLayout(LayoutKind.Sequential, Size = 64)]
    private struct ModeInfo;

    /// <summary>For reading, the numbers are the smallest, current, and largest scale. For writing, only the first counts.</summary>
    [StructLayout(LayoutKind.Sequential)]
    private struct Scale
    {
        public int Type;
        public uint Size;
        public Luid Adapter;
        public uint Source;
        public int First, Second, Third;
    }

    [LibraryImport("user32.dll", EntryPoint = "EnumDisplaySettingsW", StringMarshalling = StringMarshalling.Utf16)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool EnumDisplaySettings(string? device, int index, Mode* mode);

    [LibraryImport("user32.dll", EntryPoint = "ChangeDisplaySettingsW")]
    private static partial int ChangeDisplaySettings(Mode* mode, uint flags);

    [LibraryImport("user32.dll")]
    private static partial int GetDisplayConfigBufferSizes(uint flags, uint* paths, uint* modes);

    [LibraryImport("user32.dll")]
    private static partial int QueryDisplayConfig(uint flags, uint* pathCount, PathInfo* paths, uint* modeCount, ModeInfo* modes, nint topology);

    [LibraryImport("user32.dll")]
    private static partial int DisplayConfigGetDeviceInfo(Scale* scale);

    [LibraryImport("user32.dll")]
    private static partial int DisplayConfigSetDeviceInfo(Scale* scale);
}
