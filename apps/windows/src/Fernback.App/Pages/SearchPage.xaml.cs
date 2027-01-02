using Fernback.Core.Models;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Navigation;

namespace Fernback.App.Pages;

public sealed partial class SearchPage : Page
{
    private PageContext? _context;

    public SearchPage()
    {
        InitializeComponent();
        NavigationCacheMode = NavigationCacheMode.Required;
    }

    private SearchModel Model { get; set; } = null!;

    /// <summary>Exactly what was typed.</summary>
    public string Text { get; private set; } = "";

    public async void Search(string text)
    {
        Text = text;
        await Model.SearchAsync(text);
    }

    protected override void OnNavigatedTo(NavigationEventArgs args)
    {
        _context = (PageContext)args.Parameter;
        if (Model is null)
        {
            Model = new SearchModel(_context.Session);
            Results.Context = _context;
            Model.PropertyChanged += (_, _) => Results.Show(Model.Results);
            Bindings.Update();
        }
        if (args.NavigationMode == NavigationMode.New) Search((string)_context.Argument!);
    }

    private void OnFolderOpened(EntryItem item) => _context!.Window.OpenFolder(item.Entry.Path);
}
