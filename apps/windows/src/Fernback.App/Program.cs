using System.Diagnostics;
using Fernback.App.Windowing;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.Windows.AppLifecycle;

namespace Fernback.App;

public static class Program
{
    private static readonly TimeSpan Patience = TimeSpan.FromSeconds(20);

    [STAThread]
    public static void Main(string[] args)
    {
        WinRT.ComWrappersSupport.InitializeComWrappers();
        var options = LaunchOptions.Parse(args);

        // Opening Fernback again brings the running one to the front.
        var instance = AppInstance.FindOrRegisterForKey(options.Demo is null ? "fernback" : "fernback-demo");
        if (!instance.IsCurrent)
        {
            var activation = AppInstance.GetCurrent().GetActivatedEventArgs();
            Task.Run(() => instance.RedirectActivationToAsync(activation).AsTask()).Wait(Patience);
            if (options.IsQuit) WaitFor(instance.ProcessId);
        }
        else if (!options.IsQuit)
        {
            Application.Start(start =>
            {
                SynchronizationContext.SetSynchronizationContext(new DispatcherQueueSynchronizationContext(DispatcherQueue.GetForCurrentThread()));
                _ = new App(options, instance);
            });
        }

        // Closing the window only hides it, so getting here means that someone quit Fernback.
        if (options.IsQuit || (instance.IsCurrent && options.Demo is null)) AgentHost.Stop();
        if (options.IsUninstall) Notifier.Forget();
    }

    private static void WaitFor(uint app)
    {
        try
        {
            using var process = Process.GetProcessById((int)app);
            if (!process.WaitForExit(Patience)) AgentHost.End(process);
        }
        catch (ArgumentException)
        {
            // It's already gone.
        }
    }
}
