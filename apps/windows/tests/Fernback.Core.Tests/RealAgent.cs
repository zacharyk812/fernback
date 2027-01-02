using System.Diagnostics;
using System.IO;

namespace Fernback.Testing;

/// <summary>Runs the real agent from FERNBACK_AGENT, with its own settings in a temporary folder.</summary>
public sealed class RealAgent : IDisposable
{
    private readonly Process _process;

    public RealAgent(string? pipeName = null)
    {
        Folder = Directory.CreateTempSubdirectory("fernback-").FullName;
        var home = Directory.CreateDirectory(Path.Combine(Folder, "home")).FullName;
        PipeName = pipeName ?? (OperatingSystem.IsWindows() ? Path.GetFileName(Folder) : Path.Combine(home, "agent.sock"));
        var start = new ProcessStartInfo(Executable!, ["agent", "run"]) { UseShellExecute = false };
        start.Environment["FERNBACK_HOME"] = home;
        start.Environment["FERNBACK_PIPE"] = PipeName;
        start.Environment.Remove("FERNBACK_PASSWORD");
        _process = Process.Start(start)!;
    }

    public static string? Executable { get; } = Environment.GetEnvironmentVariable("FERNBACK_AGENT");

    public string Folder { get; }

    /// <summary>On a Mac or Linux this is a socket's path, which .NET opens the same way.</summary>
    public string PipeName { get; }

    public void Dispose()
    {
        _process.Kill(entireProcessTree: true);
        _process.WaitForExit();
        _process.Dispose();
        Directory.Delete(Folder, recursive: true);
    }
}
