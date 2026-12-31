using Fernback.App.Windowing;
using Fernback.Core.Models;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Navigation;
using Windows.System;
using DispatcherQueuePriority = Microsoft.UI.Dispatching.DispatcherQueuePriority;

namespace Fernback.App.Pages;

public sealed partial class SettingsPage : Page
{
    private PageContext? _context;

    public SettingsPage() => InitializeComponent();

    private SettingsModel Model { get; set; } = null!;

    private Preferences Preferences => _context!.Session.Preferences;

    protected override void OnNavigatedTo(NavigationEventArgs args)
    {
        _context = (PageContext)args.Parameter;
        Model = new SettingsModel(_context.Session);
        Bindings.Update();
        Theme.SelectedIndex = (int)Preferences.Theme;
        KeepIcon.IsOn = Preferences.KeepInNotificationArea;
        AppVersion.Text = $"Fernback {typeof(App).Assembly.GetName().Version?.ToString(3)}";
    }

    /// <summary>Scrolls to the folders to back up and moves the keyboard focus there.</summary>
    public void ShowFolders()
    {
        Folders.IsExpanded = true;
        DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () => AddFolderButton.Focus(FocusState.Programmatic)); // Once the page is there.
    }

    protected override void OnNavigatedFrom(NavigationEventArgs args) => Model.Dispose();

    private async void AddFolder()
    {
        if (await Files.PickFolderAsync(XamlRoot, "Choose a folder to back up", "Back up this folder") is { } folder) await Model.AddSourceAsync(folder);
    }

    private async void AddExclude()
    {
        await Model.AddExcludeAsync(NewExclude.Text);
        if (!Model.HasError) NewExclude.Text = "";
    }

    private void OnExcludeKeyDown(object sender, KeyRoutedEventArgs args)
    {
        if (args.Key == VirtualKey.Enter) AddExclude();
    }

    private async void OnRemoveSource(object sender, RoutedEventArgs args) => await Model.RemoveSourceAsync(TagOf(sender));

    private async void OnRemoveExclude(object sender, RoutedEventArgs args) => await Model.RemoveExcludeAsync(TagOf(sender));

    private void OnRemoveLoaded(object sender, RoutedEventArgs args) => AutomationProperties.SetName((UIElement)sender, $"Remove {TagOf(sender)}");

    private static string TagOf(object sender) => (string)((FrameworkElement)sender).Tag;

    private void OnThemeChanged(object sender, SelectionChangedEventArgs args)
    {
        if ((int)Preferences.Theme == Theme.SelectedIndex) return;
        Preferences.Theme = (AppTheme)Theme.SelectedIndex;
        _context!.Window.ApplyTheme();
    }

    private void OnKeepIconToggled(object sender, RoutedEventArgs args)
    {
        if (Preferences.KeepInNotificationArea != KeepIcon.IsOn) Preferences.KeepInNotificationArea = KeepIcon.IsOn;
    }
}
