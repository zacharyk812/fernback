using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;

namespace Fernback.App.Windowing;

/// <summary>Runs the agent that's installed beside this app. If the app crashes, the agent carries on.</summary>
internal static partial class AgentHost
{
    private static readonly TimeSpan Patience = TimeSpan.FromSeconds(10);
    private static readonly string Folder = Path.Combine(AppContext.BaseDirectory, "agent");
    private static readonly string Exe = Path.Combine(Folder, "fernback.exe");

    /// <summary>False in development, where someone else runs the agent.</summary>
    public static bool IsInstalled => File.Exists(Exe);

    /// <summary>Starts the agent without a console window, unless it's already running.</summary>
    public static void Start()
    {
        if (!IsInstalled || Running("fernback").Count > 0) return;
        try
        {
            Process.Start(new ProcessStartInfo(Exe, ["agent", "run"]) { CreateNoWindow = true, WorkingDirectory = Folder })?.Dispose();
        }
        catch (Win32Exception)
        {
            // The window says that it isn't running, and this is tried again.
        }
    }

    /// <summary>Stops the agent and its backup. Every part of a backup that's already stored is used again next time.</summary>
    public static void Stop()
    {
        foreach (var agent in Running("fernback")) PressControlC(agent);
        var clock = Stopwatch.StartNew();
        while (Running("fernback", "restic").Count > 0 && clock.Elapsed < Patience) Thread.Sleep(100);
        FreeConsole();
        foreach (var process in Running("fernback", "restic")) End(process);
    }

    /// <summary>Ends a process that didn't stop by itself.</summary>
    public static void End(Process process)
    {
        try
        {
            process.Kill();
            process.WaitForExit(Patience);
        }
        catch (Exception error) when (error is Win32Exception or InvalidOperationException)
        {
            // It's already gone.
        }
    }

    // The app and the agent have the same name, so this goes by the folder too.
    private static List<Process> Running(params string[] names) => [.. names.SelectMany(Process.GetProcessesByName).Where(IsOurs)];

    private static bool IsOurs(Process process)
    {
        try
        {
            return string.Equals(Path.GetDirectoryName(process.MainModule?.FileName), Folder, StringComparison.OrdinalIgnoreCase);
        }
        catch (Exception error) when (error is Win32Exception or InvalidOperationException)
        {
            return false; // Someone else's, or already gone.
        }
    }

    // The agent and restic share a hidden console. Restic takes its lock off the backup before it stops.
    private static void PressControlC(Process agent)
    {
        FreeConsole();
        if (AttachConsole((uint)agent.Id) && SetConsoleCtrlHandler(0, ignore: true)) GenerateConsoleCtrlEvent(0, 0);
    }

    [LibraryImport("kernel32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool AttachConsole(uint process);

    [LibraryImport("kernel32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool FreeConsole();

    [LibraryImport("kernel32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool SetConsoleCtrlHandler(nint handler, [MarshalAs(UnmanagedType.Bool)] bool ignore);

    [LibraryImport("kernel32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool GenerateConsoleCtrlEvent(uint kind, uint group);
}
