using Microsoft.Win32;

namespace Fernback.App.Windowing;

/// <summary>Whether Windows starts Fernback at sign-in. It's the same switch as in Settings > Apps > Startup.</summary>
public sealed class Startup(bool isDemo)
{
    // The installer writes the same entry.
    private const string Name = "Fernback";
    private const string Entries = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string Switches = @"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    private const byte On = 2, Off = 3; // Windows also uses other numbers, but the odd ones are always off.

    private bool _isOnInDemo = true;

    public bool CanChange => isDemo || AgentHost.IsInstalled;

    public bool IsOn
    {
        get
        {
            if (isDemo) return _isOnInDemo;
            using var entries = Registry.CurrentUser.OpenSubKey(Entries);
            using var switches = Registry.CurrentUser.OpenSubKey(Switches);
            var isOff = switches?.GetValue(Name) is byte[] { Length: > 0 } state && state[0] % 2 == 1;
            return entries?.GetValue(Name) is string && !isOff;
        }
        set
        {
            _isOnInDemo = value;
            if (isDemo) return;
            using var entries = Registry.CurrentUser.CreateSubKey(Entries);
            using var switches = Registry.CurrentUser.CreateSubKey(Switches);
            entries.SetValue(Name, $"\"{Environment.ProcessPath}\" --background");
            var state = new byte[12];
            state[0] = value ? On : Off;
            switches.SetValue(Name, state, RegistryValueKind.Binary);
        }
    }
}
