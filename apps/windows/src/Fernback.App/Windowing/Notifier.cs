using System.Runtime.InteropServices;
using Fernback.Core.Agent;
using Microsoft.Windows.AppNotifications;
using Microsoft.Windows.AppNotifications.Builder;

namespace Fernback.App.Windowing;

/// <summary>Tells the user about new problems, and nothing else.</summary>
internal sealed class Notifier : IDisposable
{
    private readonly bool _isDemo;
    private readonly bool _isReady;

    public Notifier(bool isDemo, Action onOpened)
    {
        _isDemo = isDemo;
        try
        {
            if (!AppNotificationManager.IsSupported()) return;
            AppNotificationManager.Default.NotificationInvoked += (_, _) => onOpened();
            AppNotificationManager.Default.Register("Fernback", new Uri(Path.Combine(AppContext.BaseDirectory, "Assets", "Fernback.png")));
            _isReady = true;
        }
        catch (COMException)
        {
            // Some PCs turn notifications off. The window and the icon still show every problem.
        }
    }

    public void Show(IReadOnlyList<Problem> problems)
    {
        if (!_isReady) return;
        var notification = new AppNotificationBuilder()
            .AddText("Your backup needs attention")
            .AddText(string.Join(". ", problems.Select(problem => problem.Message)) + ".");
        if (_isDemo) notification.SetAttributionText("Demo with sample data");
        try
        {
            AppNotificationManager.Default.Show(notification.BuildNotification());
        }
        catch (COMException)
        {
        }
    }

    /// <summary>Removes what Windows keeps about this app's notifications.</summary>
    public static void Forget()
    {
        try
        {
            AppNotificationManager.Default.UnregisterAll();
        }
        catch (COMException)
        {
        }
    }

    public void Dispose()
    {
        if (_isReady) AppNotificationManager.Default.Unregister();
    }
}
