using Fernback.Core.Demo;

namespace Fernback.App;

/// <summary>--demo shows sample data. --demo=problem, setup, or offline shows another situation.</summary>
public sealed record LaunchOptions(DemoScene? Demo)
{
    public static LaunchOptions Parse(string[] args)
    {
        var demo = args.FirstOrDefault(arg => arg.StartsWith("--demo", StringComparison.OrdinalIgnoreCase));
        if (demo is null) return new(Demo: null);
        return new(Enum.TryParse<DemoScene>(demo.Split('=')[^1], ignoreCase: true, out var scene) ? scene : DemoScene.Healthy);
    }
}
