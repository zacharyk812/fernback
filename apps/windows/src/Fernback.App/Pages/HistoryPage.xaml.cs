using Fernback.App.Controls;
using Fernback.App.Windowing;
using Fernback.Core.Models;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Navigation;

namespace Fernback.App.Pages;

public sealed partial class HistoryPage : Page
{
    private Session? _session;

    public HistoryPage() => InitializeComponent();

    private HistoryModel Model { get; set; } = null!;

    protected override async void OnNavigatedTo(NavigationEventArgs args)
    {
        var context = (PageContext)args.Parameter;
        _session = context.Session;
        Model = new HistoryModel(_session, (EntryItem)context.Argument!);
        Bindings.Update();
        await Model.LoadAsync();
    }

    protected override void OnNavigatedFrom(NavigationEventArgs args) => Model.Dispose();

    private async void OnRestore(object sender, RoutedEventArgs args)
    {
        if (sender is FrameworkElement { DataContext: VersionItem version }) await Files.RestoreAsync(XamlRoot, _session!, [version.Item]);
    }

    private void OnContextRequested(UIElement sender, ContextRequestedEventArgs args)
    {
        if (sender is not FrameworkElement { DataContext: VersionItem version } row) return;
        var menu = new CommandMenu();
        menu.Add("Restore", "\uE777", async () => await Files.RestoreAsync(XamlRoot, _session!, [version.Item]));
        menu.Add("Restore to original folder", "\uE8DE", async () => await _session!.RestoreAsync([version.Item]));
        menu.Show(row, args);
    }
}
