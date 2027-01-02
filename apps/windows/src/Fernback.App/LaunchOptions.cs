using Fernback.Core.Demo;

namespace Fernback.App;

/// <summary>
/// --demo shows sample data. --demo=working, problem, setup, or offline shows another situation.
/// --background starts without the window, for sign-in. The installer uses --quit and --uninstall, which stop the running app and its agent.
/// </summary>
public sealed record LaunchOptions(DemoScene? Demo, bool IsHidden, bool IsQuit, bool IsUninstall)
{
    public static LaunchOptions Parse(params string[] args)
    {
        var demo = args.FirstOrDefault(arg => arg.StartsWith("--demo", StringComparison.OrdinalIgnoreCase));
        DemoScene? scene = demo is null ? null : Enum.TryParse<DemoScene>(demo.Split('=')[^1], ignoreCase: true, out var chosen) ? chosen : DemoScene.Healthy;
        var isUninstall = args.Contains("--uninstall");
        return new(scene, args.Contains("--background"), isUninstall || args.Contains("--quit"), isUninstall);
    }
}
