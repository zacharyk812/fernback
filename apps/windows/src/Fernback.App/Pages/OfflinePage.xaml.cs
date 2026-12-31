using Fernback.Core.Models;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Navigation;

namespace Fernback.App.Pages;

/// <summary>Shown while the agent can't be reached. It never shows an old status.</summary>
public sealed partial class OfflinePage : Page
{
    private Session? _session;

    public OfflinePage() => InitializeComponent();

    protected override void OnNavigatedTo(NavigationEventArgs args)
    {
        _session = ((PageContext)args.Parameter).Session;
        _session.Changed += Refresh;
        Unloaded += (_, _) => _session.Changed -= Refresh;
        Refresh();
    }

    private void Refresh()
    {
        var isChecking = _session!.State == AgentState.Connecting;
        Checking.Visibility = isChecking ? Visibility.Visible : Visibility.Collapsed;
        Message.Visibility = isChecking ? Visibility.Collapsed : Visibility.Visible;
        Heading.Text = _session.Summary.Title;
        Body.Text = _session.State == AgentState.NeedsUpdate
            ? $"{_session.Summary.Detail} Install the latest version to see your backup."
            : $"{_session.Summary.Detail} This page updates by itself once it does. If that doesn't happen, restart your PC or install Fernback again.";
    }
}
