using System.ComponentModel;
using System.IO;
using System.Security.Cryptography;
using System.Security.Principal;
using System.Windows.Automation;
using Fernback.App.Smoke;
using Fernback.Core.Agent;
using Fernback.Core.Demo;
using Fernback.Testing;

// Usage: Fernback.App.Smoke <Fernback.exe> <picture folder> [quick | web]
//    or: Fernback.App.Smoke <setup.exe> <picture folder> installer
var (exe, folder, isQuick) = (Path.GetFullPath(args[0]), Path.GetFullPath(args[1]), args is [.., "quick"]);
Directory.CreateDirectory(folder);
var problems = new List<string>();
Desktop.UseRealPixels();
Desktop.AnnounceTheme();
if (args is [.., "installer"])
{
    try
    {
        await new InstallerTest(exe, folder).RunAsync();
    }
    catch (Exception error) when (error is TimeoutException or InvalidOperationException or IOException or Win32Exception or AgentException)
    {
        problems.Add($"installer: {error.Message}");
        Desktop.TakePicture(Path.Combine(folder, "failed.png"));
    }
    return Finish();
}
if (args is [.., "web"])
{
    TakeWebPictures();
    return Finish();
}

Run("demo", "--demo", app =>
{
    app.Find("Your files are protected");
    app.FindStartingWith("Documents, 14 files", ControlType.Button);
    app.FindStartingWith("index.html, changed", ControlType.ListItem);
    app.Capture("overview");
    if (!isQuick)
    {
        app.ScrollToEnd();
        app.Capture("overview-end");
    }
    AppWindow.Select(app.FindStartingWith("Documents, 78", ControlType.ListItem));
    app.FindStartingWith("Budget.xlsx", ControlType.ListItem);
    app.Capture("browse");
    if (isQuick) return;

    ((RangeValuePattern)app.Find("Backup timeline").GetCurrentPattern(RangeValuePattern.Pattern)).SetValue(16);
    app.FindStartingWith("Old address list.csv", ControlType.ListItem);
    AppWindow.Select(app.FindStartingWith("Budget.xlsx", ControlType.ListItem));
    app.Find("Budget.xlsx changed");
    app.Capture("browse-earlier");

    Desktop.Click(app.FindStartingWith("A week ago", ControlType.ListItem));
    app.FindStartingWith("Cover letter.docx", ControlType.ListItem); // Still in the same folder.
    app.Capture("browse-week-ago");
    Desktop.RightClick(app.FindStartingWith("Cover letter.docx", ControlType.ListItem));
    app.Find("Version history", ControlType.MenuItem);
    app.Capture("file-menu");
    Desktop.PressEscape();
    AppWindow.Select(app.Find("Overview", ControlType.ListItem));
    Desktop.Click(app.FindStartingWith("Chapter 2.docx, changed", ControlType.ListItem));
    app.FindStartingWith("Sources.bib", ControlType.ListItem);
    app.Find("Chapter 2.docx changed"); // It's selected, so the timeline marks it.
    app.ExpectSelected("Documents, 78");
    app.Capture("browse-recent");

    app.Type("^f");
    app.Type("chapter");
    AppWindow.Select(app.FindStartingWith("Chapter 2.docx", ControlType.ListItem));
    app.Capture("search");
    app.Click("Version history");
    app.Find("4 versions");
    app.Capture("versions");

    AppWindow.Select(app.Find("Settings", ControlType.ListItem));
    app.Find("Skipped items");
    app.Capture("settings");

    app.Resize(640, 760);
    app.Capture("settings-narrow");
    app.Click("Back");
    app.Find("4 versions");
    app.Capture("versions-narrow");
    app.TogglePane();
    app.Capture("pane-narrow");
    AppWindow.Select(app.Find("Overview", ControlType.ListItem));
    app.ScrollTo(0);
    app.Capture("overview-narrow");
    app.ScrollToEnd();
    app.Capture("overview-narrow-end");
    app.ScrollTo(0);
    app.Resize(900, 760);
    app.Capture("overview-medium");
});
if (!isQuick)
{
    Run("navigation", "--demo", CheckNavigation);
    Run("restore", "--demo", CheckSeveral);
    Run("working", "--demo=working", app =>
    {
        app.Find("Backing up, 20%…");
        app.Find("11.5 GB of 56.8 GB, about 30 minutes left");
        app.ExpectButton("Back up now", isEnabled: false);
        app.Capture("overview-working");
    });
    Run("problem", "--demo=problem", app =>
    {
        app.Find("Your backup needs attention");
        app.ExpectButton("Back up now", isEnabled: false); // It already waits for the drive.
        app.Capture("overview-problem");
        app.Capture("tray-menu", wholeScreen: true, before: () => Desktop.OpenTrayMenu("Fernback demo"));
        Desktop.PressEscape();
        app.CloseWindow();
        if (app.IsVisible) throw new InvalidOperationException("Closing the window didn't hide it.");
        Desktop.ClickTray("Fernback demo");
        if (!app.IsVisible) throw new InvalidOperationException("The notification area icon didn't bring the window back.");
        Desktop.OpenTrayMenu("Fernback demo");
        Desktop.PressKeys("q");
        app.Find("Quit Fernback?");
        app.Capture("quit");
        app.Click("Keep backing up");
    });
    // Windows doesn't show notifications from apps that run as administrator, as CI does.
    Run("notification", "--demo=problem", app =>
    {
        app.Find("Your backup needs attention");
        app.Capture("notification", wholeScreen: true, before: Desktop.OpenNotifications);
        var isShown = Desktop.HasNotification("Your backup needs attention");
        Desktop.PressEscape();
        if (!isShown) throw new InvalidOperationException("Windows didn't list the notification.");
    }, asStandardUser: true);
    Run("setup", "--demo=setup", app =>
    {
        app.Find("Set up your backup");
        app.Capture("setup");
        app.ScrollToEnd();
        app.Capture("setup-password");
    });
    Run("existing", "--demo=setup", app =>
    {
        AppWindow.Select(app.FindStartingWith("USB Drive (F:)", ControlType.ListItem));
        app.ScrollToEnd();
        FillPassword(app);
        app.Click("Start backing up");
        app.Find("Use the backup that's already there?");
        app.Capture("setup-existing");
        app.Click("Use this backup");
        app.Find("You can keep using your PC, and close this window.");
        app.Capture("overview-first");
        app.Find("Your files are protected");
    });
    Run("offline", "--demo=offline", app =>
    {
        app.Find("Fernback isn't running");
        app.Capture("offline");
    });
    RunOverPipe();
    if (RealAgent.Executable is not null) RunWithRealAgent();
}

return Finish();

int Finish()
{
    foreach (var problem in problems) Console.Error.WriteLine($"::error::{problem}");
    return problems.Count == 0 ? 0 : 1;
}

void Run(string name, string arguments, Action<AppWindow> steps, bool asStandardUser = false)
{
    Console.WriteLine(name);
    AppWindow? app = null;
    try
    {
        app = new AppWindow(exe, arguments, folder, asStandardUser);
        steps(app);
    }
    catch (Exception error) when (error is TimeoutException or InvalidOperationException or IOException or Win32Exception)
    {
        problems.Add($"{name}: {error.Message}");
        if (error is TimeoutException) app?.Capture($"failed-{name}", wholeScreen: true);
    }
    finally
    {
        app?.Dispose();
    }
    problems.AddRange(app?.Problems ?? []);
}

void CheckNavigation(AppWindow app)
{
    // From the overview, going back in time opens the first folder. It never takes the selection.
    Desktop.Click(app.FindStartingWith("Oldest backup", ControlType.ListItem));
    app.Find("Backup 1 of 90");
    app.ExpectSelected("Desktop, ");

    // Folders are steps to go back through, and their pane item stays selected below them.
    AppWindow.Select(app.FindStartingWith("Documents, 78", ControlType.ListItem));
    Desktop.Click(app.FindStartingWith("A week ago", ControlType.ListItem));
    Desktop.Click(app.FindStartingWith("Thesis, folder", ControlType.ListItem));
    app.Type("{ENTER}");
    app.FindStartingWith("Chapter 1.docx", ControlType.ListItem);
    app.ExpectSelected("Documents, 78");
    app.Type("{HOME}");
    app.Type("{ENTER}"); // The keyboard works without a click after opening a folder.
    app.Find("3 versions");
    app.ExpectSelected("Documents, 78");
    app.Type("%{LEFT}");
    app.FindStartingWith("Chapter 1.docx", ControlType.ListItem);
    Desktop.Click(app.FindStartingWith("Latest backup", ControlType.ListItem));
    app.Find("Backup 90 of 90");
    app.FindStartingWith("Sources.bib", ControlType.ListItem);
    app.ExpectSelected("Documents, 78");
    Desktop.Click(app.FindStartingWith("Documents, 78", ControlType.ListItem)); // Already selected, so it goes up.
    app.FindStartingWith("Budget.xlsx", ControlType.ListItem);
    app.Click("Back");
    app.FindStartingWith("Sources.bib", ControlType.ListItem);
    app.Click("Back");
    app.FindStartingWith("Budget.xlsx", ControlType.ListItem);

    // Search belongs to no pane item, and a folder it finds does.
    app.Type("^f");
    app.Type("coast");
    AppWindow.Select(app.FindStartingWith("Coast, folder", ControlType.ListItem));
    app.ExpectSelected(null);
    app.Click("Open");
    app.FindStartingWith("Cliffs.jpg", ControlType.ListItem);
    app.ExpectSelected("Pictures, 441");

    // From the overview, going back in time returns to the last folder.
    AppWindow.Select(app.Find("Overview", ControlType.ListItem));
    app.ExpectSelected("Overview");
    Desktop.Click(app.FindStartingWith("A month ago", ControlType.ListItem));
    app.FindStartingWith("Cliffs.jpg", ControlType.ListItem);
    app.ExpectSelected("Pictures, 441");

    // Both ways to change what's backed up lead to that part of the settings.
    AppWindow.Select(app.Find("Overview", ControlType.ListItem));
    AppWindow.Invoke(app.Find("Edit folders…", ControlType.Hyperlink));
    app.ExpectFocus("Add a folder");
    app.ExpectSelected("Settings");
    app.Click("Back");
    app.ExpectSelected("Overview");
    Desktop.RightClick(app.FindStartingWith("Pictures, 441", ControlType.ListItem));
    app.Find("Edit folders…", ControlType.MenuItem);
    app.Capture("folder-menu");
    AppWindow.Invoke(app.Find("Edit folders…", ControlType.MenuItem));
    app.ExpectFocus("Add a folder");
    app.ExpectSelected("Settings");

    app.Resize(900, 760); // Only icons.
    Desktop.Click(app.FindStartingWith("Documents, 78", ControlType.ListItem));
    app.FindStartingWith("Lease agreement.pdf", ControlType.ListItem);
    app.Capture("pane-compact");
    app.TogglePane();
    app.Capture("pane-compact-open");
}

void CheckSeveral(AppWindow app)
{
    AppWindow.Select(app.FindStartingWith("Documents, 78", ControlType.ListItem));
    Desktop.Click(app.FindStartingWith("Budget.xlsx", ControlType.ListItem));
    app.Find("Budget.xlsx changed");
    app.ExpectButton("Version history", isEnabled: true);
    Desktop.ControlClick(app.FindStartingWith("Garden plan.pdf", ControlType.ListItem));
    Desktop.ControlClick(app.FindStartingWith("Recipes, folder", ControlType.ListItem));
    app.ExpectButton("Version history", isEnabled: false);
    app.ExpectButton("Open", isEnabled: false);
    app.ExpectButton("Restore", isEnabled: true);
    app.Capture("browse-several");
    Desktop.RightClick(app.FindStartingWith("Garden plan.pdf", ControlType.ListItem)); // Keeps the selection.
    app.Find("Restore to original folder", ControlType.MenuItem);
    if (app.TryFind("Version history", ControlType.MenuItem) is not null) throw new InvalidOperationException("Version history is offered for several items.");
    app.Capture("files-menu");
    app.ChooseFromMenu("Restore to original folder");
    app.Find("Restored in the demo");
    app.Capture("restored");
    app.CloseNotices();

    // Another moment keeps the selection, and one more key selects everything.
    app.Type("%{PGUP}");
    app.Find("Backup 89 of 90");
    app.ExpectButton("Restore", isEnabled: true);
    app.ExpectButton("Version history", isEnabled: false);
    app.Type("%{PGDN}");
    app.Find("Backup 90 of 90");
    Desktop.Click(app.FindStartingWith("Budget.xlsx", ControlType.ListItem));
    app.Type("^a");
    app.Type("+{F10}");
    app.ChooseFromMenu("Restore to original folder");
    app.Find("Restored in the demo");
    app.FindEndingWith("more", ControlType.Text);
    app.CloseNotices();

    Desktop.Click(app.FindEndingWith("Go to a day", ControlType.Button));
    var day = app.FindYesterday();
    app.Capture("calendar");
    Desktop.Click(day);
    app.FindStartingWith("Yesterday at", ControlType.Button);

    // Progress comes in while the list keeps its place.
    Desktop.Click(app.FindStartingWith("Budget.xlsx", ControlType.ListItem));
    app.Type("^+b");
    app.FindStartingWith("Backing up, ", ControlType.Text);
    Expect(app.FindStartingWith("Budget.xlsx", ControlType.ListItem).Current.HasKeyboardFocus, "Progress moved the keyboard focus.");
}

void FillPassword(AppWindow app)
{
    string[] boxes = ["Password", "Type it again"];
    foreach (var box in boxes) app.TypeInto(box, "correct horse");
    Desktop.Click(app.Find("I've saved my password somewhere safe", ControlType.CheckBox));
}

// The real client in the real app, talking to a fake agent on the real pipe name.
void RunOverPipe()
{
    var server = StartServer();
    Run("pipe", "", app =>
    {
        app.Find("Your files are protected");
        server.DisposeAsync().AsTask().Wait();
        app.Find("Fernback isn't running");
        if (app.TryFind("Your files are protected") is not null) throw new InvalidOperationException("An old status is still showing.");
    });
}

// Sets up a real backup of this account's folders on the first other drive, so only CI asks for it.
void RunWithRealAgent()
{
    var documents = Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments);
    var prefix = $"Fernback check {Guid.NewGuid():N}"[..21];
    var (one, two, inside) = ($"{prefix} one.txt", $"{prefix} two.bin", "inside.txt");
    var folder = Path.Combine(documents, $"{prefix} folder");
    var target = Directory.CreateTempSubdirectory("Restored here ").FullName;
    var bytes = RandomNumberGenerator.GetBytes(300_000);
    File.WriteAllText(Path.Combine(documents, one), "Everything grows back");
    File.WriteAllBytes(Path.Combine(documents, two), bytes);
    Directory.CreateDirectory(folder);
    File.WriteAllText(Path.Combine(folder, inside), "Inside");
    using var agent = new RealAgent(PipeName());
    Run("agent", "", app =>
    {
        app.Find("Set up your backup");
        app.ScrollToEnd();
        FillPassword(app);
        app.Capture("agent-setup");
        app.Click("Start backing up");
        app.Find("Your files are protected", patience: 120);
        app.Capture("agent-overview");
        app.FindStartingWith("Fernback check", ControlType.ListItem);
        AppWindow.Select(app.FindStartingWith("Documents, ", ControlType.ListItem));
        AppWindow.Select(app.FindStartingWith(one, ControlType.ListItem));
        if (app.TryFind("Backup timeline") is not null) throw new InvalidOperationException("The timeline shows with nothing to choose.");
        app.Capture("agent-browse");
        app.Click("Version history");
        app.Find("1 version");
        app.Capture("agent-versions");

        // A version goes back beside the file that's there now.
        File.WriteAllText(Path.Combine(documents, one), "Changed since");
        Desktop.RightClick(app.Find("Latest", ControlType.Text));
        app.ChooseFromMenu("Restore to original folder");
        app.Find($"Restored {one}");
        app.Capture("agent-original");
        Expect(File.ReadAllText(Path.Combine(documents, one)) == "Changed since", "Restoring replaced a file.");
        var copy = Directory.GetFiles(documents, $"{prefix} one*").Single(path => Path.GetFileName(path) != one);
        Expect(File.ReadAllText(copy) == "Everything grows back", "The restored copy is different.");
        app.CloseNotices();
        app.Click("Back");

        // Several at once, through Windows' own folder picker.
        Desktop.Click(app.FindStartingWith($"{prefix} folder", ControlType.ListItem));
        Desktop.ControlClick(app.FindStartingWith(one, ControlType.ListItem));
        Desktop.ControlClick(app.FindStartingWith(two, ControlType.ListItem));
        app.Type("^+r");
        app.PickFolder("Choose where to restore 3 items", target, "Restore here", "agent-picker");
        app.Find("Restored 3 items");
        app.Capture("agent-restored");
        Expect(File.ReadAllText(Path.Combine(target, one)) == "Everything grows back", "The first file is different.");
        Expect(File.ReadAllBytes(Path.Combine(target, two)).AsSpan().SequenceEqual(bytes), "The second file is different.");
        Expect(File.ReadAllText(Path.Combine(target, $"{prefix} folder", inside)) == "Inside", "The folder is different.");
        app.Click("Show in File Explorer");
        Desktop.ExpectInExplorer(Path.GetFileName(target), prefix, 3, () => app.TakeScreen("agent-explorer"));
        app.CloseNotices();

        // The original folder is gone.
        Directory.Delete(folder, recursive: true);
        Desktop.Click(app.FindStartingWith($"{prefix} folder", ControlType.ListItem));
        app.Type("{ENTER}");
        Desktop.RightClick(app.FindStartingWith(inside, ControlType.ListItem));
        app.ChooseFromMenu("Restore to original folder");
        app.Find($"Couldn't restore {inside}");
        app.Find($"The folder {folder} no longer exists. Use Restore to choose another place.");
        app.Capture("agent-gone");
    });
    foreach (var file in Directory.GetFiles(documents, $"{prefix}*")) File.Delete(file);
    if (Directory.Exists(folder)) Directory.Delete(folder, recursive: true);
    Directory.Delete(target, recursive: true);
}

static void Expect(bool isTrue, string otherwise)
{
    if (!isTrue) throw new InvalidOperationException(otherwise);
}

string PipeName() => PipeAgent.PipeName(WindowsIdentity.GetCurrent().User!.Value);

FakeAgentServer StartServer() => new(new DemoAgent(DemoScene.Healthy, TimeProvider.System), PipeName());

// Sample data over the pipe, so the pictures look like the app does for its users.
void TakeWebPictures()
{
    Display.UseDoubleScale();
    var server = StartServer();
    Run("web", "", app =>
    {
        app.Find("Your files are protected");
        app.ResizeVisible(1100, 700);
        app.FindStartingWith("Documents, 14 files", ControlType.Button);
        app.CaptureAlone("overview");
        Desktop.Click(app.FindStartingWith("Documents, 14 files", ControlType.Button));
        app.FindStartingWith("Budget.xlsx", ControlType.ListItem);
        ((RangeValuePattern)app.Find("Backup timeline").GetCurrentPattern(RangeValuePattern.Pattern)).SetValue(65);
        AppWindow.Settle();
        Desktop.Click(app.FindStartingWith("Budget.xlsx", ControlType.ListItem));
        app.Find("Budget.xlsx changed");
        app.CaptureAlone("browse");
    });
    server.DisposeAsync().AsTask().Wait();
}
