using Fernback.Core.Models;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Navigation;

namespace Fernback.App.Pages;

public sealed partial class BrowsePage : Page
{
    public BrowsePage()
    {
        InitializeComponent();
        NavigationCacheMode = NavigationCacheMode.Required; // Coming back from a file's versions keeps the place.
    }

    private MainWindow? _window;

    private BrowseModel Model { get; set; } = null!;

    protected override void OnNavigatedTo(NavigationEventArgs args)
    {
        var context = (PageContext)args.Parameter;
        if (Model is null)
        {
            _window = context.Window;
            Model = _window.Browse;
            Entries.Context = context;
            Timeline.Attach(Model, () => context.Session.Now);
            Model.PropertyChanged += (_, _) => Show();
            Bindings.Update();
            Show();
        }
        if (context.Argument is string path && path != Model.Path) _ = Model.OpenAsync(path);
    }

    private void Show()
    {
        if (!ReferenceEquals(Crumbs.ItemsSource, Model.Crumbs)) Crumbs.ItemsSource = Model.Crumbs;
        Entries.Show(Model.Entries, Model.Highlight);
    }

    private void OnCrumbClicked(BreadcrumbBar sender, BreadcrumbBarItemClickedEventArgs args) => _window!.OpenFolder(((Crumb)args.Item).Path);

    private void OnFolderOpened(EntryItem item)
    {
        Entries.FocusNext();
        _window!.OpenFolder(item.Entry.Path);
    }

    private async void OnSelectionChanged(EntryItem? item) => await Model.FollowAsync(item);

    private void OnUp(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        args.Handled = true;
        if (Model.Above is not { } folder) return;
        Entries.FocusNext();
        _window!.OpenFolder(folder);
    }

    private async void Retry() => await Model.LoadAsync();
}
