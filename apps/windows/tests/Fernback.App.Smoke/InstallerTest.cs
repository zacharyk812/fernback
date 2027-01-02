using System.Diagnostics;
using System.IO;
using System.Security.Cryptography;
using System.Security.Principal;
using System.Windows.Automation;
using Fernback.Core.Agent;
using Microsoft.Win32;

namespace Fernback.App.Smoke;

/// <summary>Installs, updates, and uninstalls Fernback for real, with a real backup on another drive. It changes this account, so it only runs in CI.</summary>
internal sealed class InstallerTest
{
    private const string Run = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string Approved = @"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    private const string Uninstall = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\io.github.zacharyk812.fernback_is1";
    private const string Silent = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART";
    private const long BigFile = 1_500_000_000;

    private static readonly string Local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
    private static readonly string Data = Path.Combine(Local, "Fernback");
    private static readonly string App = Path.Combine(Local, @"Programs\Fernback");
    private static readonly string Exe = Path.Combine(App, "Fernback.exe");
    private static readonly string Agent = Path.Combine(App, @"agent\fernback.exe");
    private static readonly string Restic = Path.Combine(App, @"agent\restic.exe");
    private static readonly string StartMenu = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "Fernback.lnk");
    private static readonly string Shortcut = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "Fernback.lnk");

    private readonly string _setup, _pictures;
    private readonly string _files = Directory.CreateTempSubdirectory("Fernback files ").FullName;
    private readonly string _restored = Directory.CreateTempSubdirectory("Fernback restored ").FullName;
    private readonly string _repo = Path.Combine(DriveInfo.GetDrives().First(drive => drive is { IsReady: true, DriveType: DriveType.Fixed } && drive.Name[0] != 'C').Name, "Fernback installer test");
    private readonly PipeAgent _client = new(PipeAgent.PipeName(WindowsIdentity.GetCurrent().User!.Value));

    public InstallerTest(string setup, string pictures)
    {
        if (Environment.GetEnvironmentVariable("CI") is null) throw new InvalidOperationException("This installs and uninstalls Fernback, so it only runs in CI.");
        (_setup, _pictures) = (setup, pictures);
    }

    public async Task RunAsync()
    {
        Say("Installs silently");
        Install();
        Expect(ReadRun() == $"\"{Exe}\" --background", $"The sign-in entry is {ReadRun()}.");
        Expect(File.Exists(StartMenu), "It isn't in the Start menu.");
        Expect(!File.Exists(Shortcut), "It added a desktop shortcut without asking.");
        Expect(File.Exists(Path.Combine(App, @"licenses\restic.txt")), "Restic's license is missing.");
        CheckNothingElseIsNeeded();
        await UntilAsync("the agent", () => IsRunning(Agent));
        Expect(!(await StatusAsync()).IsSetUp, "It's already set up.");
        Expect(AutomationElement.RootElement.FindAll(TreeScope.Children, Condition.TrueCondition).Cast<AutomationElement>().All(window => !Of(Exe, Agent).Contains(window.Current.ProcessId)), "It opened a window.");

        Say("Backs up, and shows how far it is");
        await File.WriteAllTextAsync(Path.Combine(_files, "note.txt"), "Everything grows back");
        WriteBigFile("first.bin");
        var app = Open();
        app.Find("Set up your backup");
        await _client.SetUpAsync(_repo, [_files], "correct horse battery");
        app.FindEndingWith("left", ControlType.Text);
        app.Find("You can keep using your PC, and close this window.");
        app.Capture("installed-first-backup");
        await UntilAsync("the first backup", async () => await StatusAsync() is { LastBackup: not null, Phase: Phase.Idle });
        app.Find("Your files are protected");
        await RestoreNoteAsync();

        Say("Brings the agent back after a crash");
        var crashed = Of(Agent).Single();
        Process.GetProcessById(crashed).Kill();
        await UntilAsync("a new agent", () => Of(Agent) is [var agent] && agent != crashed);
        Expect((await StatusAsync()).LastBackup is not null, "The new agent forgot the backup.");
        app.Find("Your files are protected");

        Say("Shares one switch with Windows' own settings");
        app.Find("Settings", ControlType.ListItem);
        AppWindow.Select(app.Find("Settings", ControlType.ListItem));
        ExpectSwitch(app, ToggleState.On);
        app.ScrollToEnd();
        app.Capture("installed-settings");
        app.CloseWindow();
        TurnOffInWindows();
        app = Open();
        ExpectSwitch(app, ToggleState.Off);
        ((TogglePattern)app.Find("Start Fernback when you sign in", ControlType.Button).GetCurrentPattern(TogglePattern.Pattern)).Toggle();
        ExpectSwitch(app, ToggleState.On);
        Expect(IsApproved(), "Windows still has it turned off.");
        ((TogglePattern)app.Find("Start Fernback when you sign in", ControlType.Button).GetCurrentPattern(TogglePattern.Pattern)).Toggle();
        Expect(!IsApproved(), "Windows still has it turned on.");
        app.CloseWindow();

        Say("Stops a backup cleanly");
        WriteBigFile("second.bin");
        await BackUpUntilResticRunsAsync();
        Start(Exe, "--quit");
        Expect(Of(Exe, Agent, Restic).Length == 0, "Something still runs after quitting.");
        Expect(Directory.GetFiles(Path.Combine(_repo, "locks")).Length == 0, "Quitting left a lock on the backup.");

        Say("Updates while it backs up");
        Process.Start(Exe, "--background").Dispose();
        WriteBigFile("third.bin");
        await UntilAsync("the agent", () => IsRunning(Agent));
        await BackUpUntilResticRunsAsync();
        var (before, last) = (Of(Exe, Agent), (await StatusAsync()).LastBackup);
        Install();
        await UntilAsync("the new agent", () => Of(Agent).Length == 1);
        Expect(!Of(Exe, Agent).Intersect(before).Any(), "The old version still runs.");
        Expect(!IsApproved(), "The update turned on starting at sign-in again.");
        await _client.BackUpAsync(); // The next one would only be in an hour.
        await UntilAsync("a backup after the update", async () => await StatusAsync() is { Phase: Phase.Idle } status && status.LastBackup > last);
        var after = await StatusAsync();
        Expect(after is { Problems: [], Error: null }, $"After the update: {after.Error} {string.Join(", ", after.Problems)}");
        await RestoreNoteAsync();
        CheckBackup();

        Say("Asks before it quits");
        Desktop.OpenTrayMenu("Fernback");
        Desktop.PressKeys("q");
        app = new AppWindow(Process.GetProcessById(Of(Exe).Single()), _pictures);
        app.Find("Quit Fernback?");
        app.Capture("installed-quit");
        app.Click("Quit");
        await UntilAsync("everything to stop", () => Of(Exe, Agent, Restic).Length == 0);

        Say("Uninstalls silently, and keeps the backup and the settings");
        Process.Start(Exe, "--background").Dispose();
        await UntilAsync("the agent", () => IsRunning(Agent));
        Start(Path.Combine(App, "unins000.exe"), Silent);
        await CheckUninstalledAsync();

        Say("Installs with the wizard, without administrator rights");
        StandardUser.Start(_setup, "").Dispose();
        var install = Desktop.FindIn("Setup", "Install", ControlType.Button);
        Picture("wizard-start");
        Desktop.Click(install);
        Desktop.FindIn("Setup", "Finish", ControlType.Button);
        Picture("wizard-finish");
        Desktop.Click(Desktop.FindIn("Setup", "Finish", ControlType.Button));
        await UntilAsync("the app", () => Of(Exe).Length == 1);
        app = new AppWindow(Process.GetProcessById(Of(Exe).Single()), _pictures);
        app.Find("Your files are protected"); // The settings were still there.
        app.Capture("installed-overview");
        Expect(!File.Exists(Shortcut), "It added a desktop shortcut without asking.");

        StandardUser.Start(Path.Combine(App, "unins000.exe"), "").Dispose();
        var yes = Desktop.FindIn("Fernback Uninstall", "Yes", ControlType.Button);
        Picture("uninstall");
        Desktop.Click(yes);
        Desktop.Click(Desktop.FindIn("Fernback Uninstall", "OK", ControlType.Button));
        await CheckUninstalledAsync();
    }

    private void Install() => Start(_setup, $"{Silent} /LOG=\"{Path.Combine(_pictures, "install.log")}\"");

    private async Task CheckUninstalledAsync()
    {
        await UntilAsync("the program to go", () => !Directory.Exists(App));
        Expect(Of(Exe, Agent, Restic).Length == 0, "It still runs.");
        Expect(ReadRun() is null && Read(Approved, "Fernback") is null, "The sign-in entry is still there.");
        Expect(Read(Uninstall, "DisplayName") is null, "Windows still lists it as installed.");
        Expect(!File.Exists(StartMenu), "It's still in the Start menu.");
        Expect(Directory.GetFiles(Data, "*password*").Length == 1, "The password is gone.");
        Expect(Directory.GetFiles(Path.Combine(_repo, "snapshots")).Length > 1, "The backup is gone.");
    }

    /// <summary>A clean PC has no Visual C++ files, so nothing may ask for one that isn't included.</summary>
    private static void CheckNothingElseIsNeeded()
    {
        foreach (var file in Directory.EnumerateFiles(App, "*", SearchOption.AllDirectories).Where(file => Path.GetExtension(file) is ".dll" or ".exe"))
        {
            var text = System.Text.Encoding.Latin1.GetString(File.ReadAllBytes(file));
            foreach (var library in (string[])["VCRUNTIME140.dll", "VCRUNTIME140_1.dll", "MSVCP140.dll"])
                Expect(!text.Contains(library, StringComparison.OrdinalIgnoreCase) || File.Exists(Path.Combine(App, library)), $"{Path.GetFileName(file)} needs {library}.");
        }
    }

    private void CheckBackup()
    {
        var start = new ProcessStartInfo(Restic, ["check", "--read-data", "--repo", _repo]);
        start.Environment["RESTIC_PASSWORD"] = "correct horse battery";
        using var check = Process.Start(start)!;
        check.WaitForExit();
        Expect(check.ExitCode == 0, "The backup is damaged.");
    }

    private async Task RestoreNoteAsync()
    {
        var path = (await _client.SearchAsync("note.txt", 1)).Single().Path;
        var copy = await _client.RestoreAsync(path, null, _restored);
        Expect(await File.ReadAllTextAsync(copy) == "Everything grows back", "The restored file is different.");
    }

    private async Task BackUpUntilResticRunsAsync()
    {
        await _client.BackUpAsync();
        await UntilAsync("restic to write", async () => (await StatusAsync()).Phase == Phase.BackingUp && IsRunning(Restic) && Directory.GetFiles(Path.Combine(_repo, "locks")).Length > 0);
    }

    private void WriteBigFile(string name)
    {
        using var file = File.Create(Path.Combine(_files, name));
        var block = new byte[10_000_000];
        for (long written = 0; written < BigFile; written += block.Length)
        {
            RandomNumberGenerator.Fill(block);
            file.Write(block);
        }
    }

    private AppWindow Open()
    {
        Start(Exe, ""); // It hands over to the one that's running.
        return new AppWindow(Process.GetProcessById(Of(Exe).Single()), _pictures);
    }

    private void TurnOffInWindows()
    {
        Process.Start(new ProcessStartInfo("ms-settings:startupapps") { UseShellExecute = true })?.Dispose();
        var toggle = Desktop.FindIn("Settings", "Fernback", ControlType.Button);
        ((ScrollItemPattern)toggle.GetCurrentPattern(ScrollItemPattern.Pattern)).ScrollIntoView();
        Picture("windows-startup-settings");
        ((TogglePattern)toggle.GetCurrentPattern(TogglePattern.Pattern)).Toggle();
        Thread.Sleep(1500);
        foreach (var settings in Process.GetProcessesByName("SystemSettings")) settings.Kill();
        Expect(!IsApproved(), "Windows' own switch stores this somewhere else.");
    }

    private static void ExpectSwitch(AppWindow app, ToggleState expected)
    {
        var toggle = app.Find("Start Fernback when you sign in", ControlType.Button);
        var state = ((TogglePattern)toggle.GetCurrentPattern(TogglePattern.Pattern)).Current.ToggleState;
        Expect(state == expected, $"The switch is {state}.");
    }

    private static string? ReadRun() => Read(Run, "Fernback") as string;

    private static bool IsApproved() => Read(Approved, "Fernback") is not byte[] state || state[0] % 2 == 0;

    private static object? Read(string key, string name)
    {
        using var opened = Registry.CurrentUser.OpenSubKey(key);
        return opened?.GetValue(name);
    }

    private static void Start(string exe, string arguments)
    {
        using var process = Process.Start(new ProcessStartInfo(exe, arguments))!;
        if (!process.WaitForExit(TimeSpan.FromMinutes(3))) throw new TimeoutException($"{Path.GetFileName(exe)} {arguments} didn't finish.");
        Expect(process.ExitCode == 0, $"{Path.GetFileName(exe)} {arguments} ended with {process.ExitCode}.");
    }

    private static bool IsRunning(string exe) => Of(exe).Length > 0;

    private static int[] Of(params string[] exes) => [.. exes.SelectMany(exe => Process.GetProcessesByName(Path.GetFileNameWithoutExtension(exe)).Where(process => IsFrom(process, exe)).Select(process => process.Id))];

    private static bool IsFrom(Process process, string exe)
    {
        try
        {
            return string.Equals(process.MainModule?.FileName, exe, StringComparison.OrdinalIgnoreCase);
        }
        catch (Exception error) when (error is InvalidOperationException or System.ComponentModel.Win32Exception)
        {
            return false;
        }
    }

    private async Task<AgentStatus> StatusAsync()
    {
        for (var tries = 0; ; tries++)
        {
            try
            {
                await foreach (var status in _client.WatchAsync()) return status;
            }
            catch (AgentException) when (tries < 20)
            {
                await Task.Delay(500);
            }
        }
    }

    private static Task UntilAsync(string what, Func<bool> condition) => UntilAsync(what, () => Task.FromResult(condition()));

    private static async Task UntilAsync(string what, Func<Task<bool>> condition)
    {
        var clock = Stopwatch.StartNew();
        while (!await condition())
        {
            if (clock.Elapsed.TotalSeconds > 90) throw new TimeoutException($"Waited too long for {what}.");
            await Task.Delay(200);
        }
    }

    private void Picture(string name) => Desktop.TakePicture(Path.Combine(_pictures, $"{name}.png"));

    private static void Say(string what) => Console.WriteLine($"{DateTime.Now:T} {what}");

    private static void Expect(bool isTrue, string otherwise)
    {
        if (!isTrue) throw new InvalidOperationException(otherwise);
    }
}
