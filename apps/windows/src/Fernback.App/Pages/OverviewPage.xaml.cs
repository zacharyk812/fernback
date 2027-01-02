using Fernback.Core.Models;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Navigation;
using Windows.System;

namespace Fernback.App.Pages;

public sealed partial class OverviewPage : Page
{
    private const double WideContent = 660;

    private MainWindow? _window;

    public OverviewPage()
    {
        InitializeComponent();
        NavigationCacheMode = NavigationCacheMode.Required; // Coming back keeps the place.
    }

    private OverviewModel Model { get; set; } = null!;

    protected override void OnNavigatedTo(NavigationEventArgs args)
    {
        if (Model is not null) return;
        var context = (PageContext)args.Parameter;
        _window = context.Window;
        Model = _window.Overview;
        Track.Attach(_window.Browse, () => context.Session.Now);
        Model.PropertyChanged += (_, _) => Show();
        Bindings.Update();
        Show();
    }

    private void Show()
    {
        VisualStateManager.GoToState(this, Model.Summary.Level.ToString(), useTransitions: false);
        Arrange();
    }

    /// <summary>Two columns if there's room and something for both.</summary>
    private void Arrange()
    {
        var isWide = Sections.ActualWidth >= WideContent;
        VisualStateManager.GoToState(this, isWide && Model.HasRecent ? "TwoColumns" : "OneColumn", useTransitions: false);
    }

    private void OnSizeChanged(object sender, SizeChangedEventArgs args)
    {
        if (Model is not null) Arrange();
    }

    private async void BackUp() => await Model.BackUpAsync();

    private async void Test() => await Model.TestAsync();

    private void BrowseFiles() => _window!.OpenFiles();

    private void EditFolders() => _window!.EditFolders();

    private void OnFolder(object sender, RoutedEventArgs args)
    {
        if (sender is FrameworkElement { DataContext: FolderItem folder }) _window!.OpenFolder(folder.Path);
    }

    private void OnRecent(object sender, ItemClickEventArgs args) => _window!.OpenFile(((RecentItem)args.ClickedItem).Entry);

    private void OnAdvice(object sender, RoutedEventArgs args)
    {
        switch (((sender as FrameworkElement)?.DataContext as Advice)?.Action)
        {
            case AdviceAction.BackUp: BackUp(); break;
            case AdviceAction.Test: Test(); break;
            case AdviceAction.EditSettings: _window!.OpenSettings(); break;
            case AdviceAction.SetClock: _ = Launcher.LaunchUriAsync(new Uri("ms-settings:dateandtime")); break;
        }
    }
}
