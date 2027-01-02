using System.Security.Principal;
using Fernback.App.Windowing;
using Fernback.Core.Agent;
using Fernback.Core.Demo;
using Fernback.Core.Models;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.Windows.AppLifecycle;
using Windows.ApplicationModel.Activation;
using LaunchActivatedEventArgs = Microsoft.UI.Xaml.LaunchActivatedEventArgs;

namespace Fernback.App;

public sealed partial class App : Application
{
    private readonly CancellationTokenSource _stop = new();
    private readonly LaunchOptions _options;
    private readonly AppInstance _instance;
    private MainWindow? _window;
    private Notifier? _notifier;
    private TrayIcon? _tray;
    private DispatcherQueueTimer? _clock;

    public App(LaunchOptions options, AppInstance instance)
    {
        (_options, _instance) = (options, instance);
        UnhandledException += (_, args) => Console.Error.WriteLine(args.Exception); // For whoever starts the app from a script.
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        var session = NewSession();
        IPlaces places = _options.Demo is null ? new RealPlaces() : new DemoPlaces();
        _window = new MainWindow(session, places);
        var isInstalled = _options.Demo is null && AgentHost.IsInstalled;
        _tray = new TrayIcon(_window, session, quit: () => _ = ConfirmQuitAsync(asks: isInstalled || session.Agent.IsDemo));
        _window.Closed += (_, _) => CleanUp();
        _window.CanHide = () => isInstalled || _tray.IsShown;

        _instance.Activated += (_, args) => _window.DispatcherQueue.TryEnqueue(() => OnOpenedAgain(args));
        _notifier = new Notifier(session.Agent.IsDemo, onOpened: () => _window.DispatcherQueue.TryEnqueue(_window.BringToFront));
        session.NewProblems += _notifier.Show;

        _clock = _window.DispatcherQueue.CreateTimer();
        _clock.Interval = TimeSpan.FromSeconds(30);
        _clock.Tick += (_, _) => session.Refresh();
        _clock.Start();

        if (isInstalled)
        {
            AgentHost.Start();
            session.Changed += () => { if (session.State == AgentState.NotRunning) AgentHost.Start(); };
        }
        _ = session.RunAsync(_stop.Token);
        if (!_options.IsHidden) _window.Activate();
    }

    private void OnOpenedAgain(AppActivationArguments args)
    {
        var options = LaunchOptions.Parse(((args.Data as ILaunchActivatedEventArgs)?.Arguments ?? "").Split(' '));
        if (options.IsQuit) Quit();
        else if (!options.IsHidden) _window!.BringToFront();
    }

    private async Task ConfirmQuitAsync(bool asks)
    {
        if (!asks || await _window!.ConfirmQuitAsync()) Quit();
    }

    private Session NewSession()
    {
        if (_options.Demo is { } scene) return new(new DemoAgent(scene, TimeProvider.System), new Preferences(null), TimeProvider.System);
        using var user = WindowsIdentity.GetCurrent();
        var folder = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Fernback");
        return new(new PipeAgent(PipeAgent.PipeName(user.User!.Value)), new Preferences(Path.Combine(folder, "windows-app.json")), TimeProvider.System);
    }

    private void Quit()
    {
        _window!.CanHide = () => false;
        _window.Close();
    }

    private void CleanUp()
    {
        _clock?.Stop();
        _stop.Cancel();
        _tray?.Dispose();
        _notifier?.Dispose();
        Exit();
    }
}
