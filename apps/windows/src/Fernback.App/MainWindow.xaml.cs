using Fernback.App.Pages;
using Fernback.App.Windowing;
using Fernback.Core.Agent;
using Fernback.Core.Models;
using Microsoft.UI.System;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media.Animation;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Navigation;
using Windows.UI.ViewManagement;
using WinRT.Interop;

namespace Fernback.App;

/// <summary>What pages get when they open.</summary>
public sealed record PageContext(Session Session, MainWindow Window, object? Argument = null);

public sealed partial class MainWindow : Window
{
    private const int StartWidth = 1120, StartHeight = 760, SmallestWidth = 640, SmallestHeight = 480;

    private readonly IPlaces _places;
    private readonly ThemeSettings _themes;
    private Type? _page;
    private string? _fileFolder;
    private bool _isReady;
    private bool _isAsking;

    public MainWindow(Session session, IPlaces places)
    {
        Startup = new Startup(session.Agent.IsDemo);
        (Session, _places) = (session, places);
        Browse = new BrowseModel(session);
        Overview = new OverviewModel(session, Browse, new Digest(session));
        InitializeComponent();
        if (session.Agent.IsDemo)
        {
            AppTitleBar.Subtitle = "Demo with sample data";
            Title = "Fernback demo";
        }

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        AppWindow.TitleBar.PreferredHeightOption = TitleBarHeightOption.Tall;
        AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "Assets", "Fernback.ico"));
        SetSize();
        ApplyTheme();
        _themes = ThemeSettings.CreateForWindowId(AppWindow.Id);
        _themes.Changed += (_, _) => ShowLogo();
        Root.ActualThemeChanged += (_, _) => ShowLogo();
        ShowLogo();

        AppWindow.Closing += OnClosing;
        Root.SizeChanged += (_, args) =>
        {
            SearchBox.Width = Math.Clamp(args.NewSize.Width - 560, 160, 440);
            SearchBox.PlaceholderText = SearchBox.Width < 240 ? "Search" : "Search all backups";
        };
        Overview.PropertyChanged += (_, _) => FillPane();
        Browse.PropertyChanged += (_, _) => ShowSelection();
        FillPane();
        Session.Changed += Refresh;
        Refresh();
    }

    public Session Session { get; }

    // Shared, so the pane and every page show the same moment.
    public BrowseModel Browse { get; }
    public OverviewModel Overview { get; }

    public Startup Startup { get; }

    /// <summary>Whether closing the window should leave the notification area icon running.</summary>
    public Func<bool> CanHide { get; set; } = () => false;

    public void BringToFront()
    {
        AppWindow.Show();
        if (AppWindow.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized } presenter) presenter.Restore();
        Activate();
        Native.SetForegroundWindow(WindowNative.GetWindowHandle(this));
    }

    /// <summary>Says what quitting means for backups, and asks if that's fine.</summary>
    public async Task<bool> ConfirmQuitAsync()
    {
        BringToFront();
        if (_isAsking) return false;
        _isAsking = true;
        while (!Root.IsLoaded) await Task.Delay(50); // It might never have been open.
        var dialog = new ContentDialog
        {
            XamlRoot = Root.XamlRoot,
            RequestedTheme = Root.ActualTheme,
            Title = "Quit Fernback?",
            Content = $"Backups stop until you open Fernback again{(Startup.IsOn ? " or sign in to Windows" : "")}. To keep backing up, close the window instead.",
            PrimaryButtonText = "Quit",
            CloseButtonText = "Keep backing up",
            DefaultButton = ContentDialogButton.Close,
            Style = (Style)Application.Current.Resources["DefaultContentDialogStyle"],
        };
        var answer = await dialog.ShowAsync();
        _isAsking = false;
        return answer == ContentDialogResult.Primary;
    }

    public void ApplyTheme()
    {
        (Root.RequestedTheme, AppWindow.TitleBar.PreferredTheme) = Session.Preferences.Theme switch
        {
            AppTheme.Light => (ElementTheme.Light, TitleBarTheme.Light),
            AppTheme.Dark => (ElementTheme.Dark, TitleBarTheme.Dark),
            _ => (ElementTheme.Default, TitleBarTheme.UseDefaultAppMode),
        };
    }

    public void Open(Type page, object? argument = null, NavigationTransitionInfo? transition = null) =>
        Pages.Navigate(page, new PageContext(Session, this, argument), transition);

    /// <summary>Shows a folder at the chosen moment.</summary>
    public void OpenFolder(string path, NavigationTransitionInfo? transition = null)
    {
        if (_page == typeof(BrowsePage) && Browse.Path == path) return;
        Open(typeof(BrowsePage), path, _page == typeof(BrowsePage) ? new SuppressNavigationTransitionInfo() : transition); // Each folder is a step to go back to.
    }

    /// <summary>Shows a file in its folder, in the latest backup.</summary>
    public void OpenFile(Entry entry)
    {
        _ = Browse.ShowAsync(entry);
        OpenFiles();
    }

    /// <summary>Shows the last folder that was open, or the first one.</summary>
    public void OpenFiles(NavigationTransitionInfo? transition = null) => OpenFolder(Browse.Path, transition);

    public void OpenSettings() => Navigation.SelectedItem = Navigation.SettingsItem;

    /// <summary>Opens the settings at the folders to back up.</summary>
    public void EditFolders()
    {
        OpenSettings();
        (Pages.Content as SettingsPage)?.ShowFolders();
    }

    private void ShowLogo()
    {
        // In high contrast, the window's color can differ from the app's theme.
        var isDark = _themes.HighContrast ? new UISettings().GetColorValue(UIColorType.Background).G < 128 : Root.ActualTheme == ElementTheme.Dark;
        var file = isDark ? "LogoDark.png" : "LogoLight.png";
        AppTitleBar.IconSource = new ImageIconSource { ImageSource = new BitmapImage(new Uri($"ms-appx:///Assets/{file}")) };
    }

    private void SetSize()
    {
        var scale = Native.GetDpiForWindow(WindowNative.GetWindowHandle(this)) / 96.0;
        var area = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Nearest).WorkArea;
        var (width, height) = (Math.Min((int)(StartWidth * scale), area.Width), Math.Min((int)(StartHeight * scale), area.Height));
        AppWindow.MoveAndResize(new(area.X + (area.Width - width) / 2, area.Y + (area.Height - height) / 2, width, height));
        if (AppWindow.Presenter is OverlappedPresenter presenter)
        {
            presenter.PreferredMinimumWidth = (int)(SmallestWidth * scale);
            presenter.PreferredMinimumHeight = (int)(SmallestHeight * scale);
        }
    }

    private void Refresh()
    {
        var instead = Session switch
        {
            { State: AgentState.Running, Status.IsSetUp: true } => null,
            { State: AgentState.Running } => typeof(SetupPage),
            _ => typeof(OfflinePage),
        };
        if (instead is null) Instead.Content = null;
        else if (Instead.Content?.GetType() != instead) Instead.Navigate(instead, new PageContext(Session, this, _places), new SuppressNavigationTransitionInfo());

        var isReady = instead is null;
        if (isReady && !_isReady) _ = Browse.LoadAsync(); // At the start, and after the agent was away.
        _isReady = isReady;
        Navigation.Visibility = isReady ? Visibility.Visible : Visibility.Collapsed;
        SearchBox.Visibility = Navigation.Visibility;
        AppTitleBar.IsPaneToggleButtonVisible = isReady;
        AppTitleBar.IsBackButtonVisible = isReady && Pages.CanGoBack;
        ProblemBadge.Visibility = Session.Summary.Level == Level.Attention ? Visibility.Visible : Visibility.Collapsed;
        if (isReady && Navigation.SelectedItem is null && Pages.Content is null) Navigation.SelectedItem = OverviewItem;
    }

    private void OnNavigationChanged(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        if (args.SelectedItem is { } item && !ReferenceEquals(item, CurrentItem())) GoTo(item, args.RecommendedNavigationTransitionInfo);
    }

    // Also covers what a new selection doesn't: backups, and going up to a folder that's already selected.
    private void OnNavigationInvoked(NavigationView sender, NavigationViewItemInvokedEventArgs args) =>
        GoTo(args.InvokedItemContainer, args.RecommendedNavigationTransitionInfo);

    private void GoTo(object item, NavigationTransitionInfo transition)
    {
        switch ((item as FrameworkElement)?.Tag)
        {
            case FolderItem folder:
                OpenFolder(folder.Path, transition);
                return;
            case BackupMoment moment:
                _ = Browse.SelectAsync(moment.Snapshot);
                OpenFiles(transition);
                return;
        }
        var page = ReferenceEquals(item, OverviewItem) ? typeof(OverviewPage) : typeof(SettingsPage);
        if (_page != page) Open(page, transition: transition);
    }

    /// <summary>The pane item for what's showing. Search belongs to none.</summary>
    private object? CurrentItem()
    {
        if (_page == typeof(OverviewPage)) return OverviewItem;
        if (_page == typeof(SettingsPage)) return Navigation.SettingsItem;
        var path = _page == typeof(BrowsePage) ? Browse.Path : _page == typeof(HistoryPage) ? _fileFolder : null;
        return path is null ? null : Navigation.MenuItems.FirstOrDefault(item => item is NavigationViewItem { Tag: FolderItem folder } && TimelinePath.IsInside(path, folder.Path));
    }

    private void ShowSelection()
    {
        var item = CurrentItem();
        if (_page is not null && !ReferenceEquals(Navigation.SelectedItem, item)) Navigation.SelectedItem = item;
    }

    private void FillPane()
    {
        PaneItems.Fill(Navigation.MenuItems, FoldersHeader, Overview.Folders, FolderMenu);
        PaneItems.Fill(Navigation.MenuItems, GoBackHeader, Overview.GoBackTo);
        GoBackHeader.Visibility = Overview.GoBackTo.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        ShowSelection();
    }

    private void OnNavigated(object sender, NavigationEventArgs args)
    {
        _page = args.SourcePageType;
        _fileFolder = args.Parameter is PageContext { Argument: EntryItem item } ? TimelinePath.Parent(item.Entry.Path) : null;
        AppTitleBar.IsBackButtonVisible = Pages.CanGoBack;
        if (args.Content is SearchPage search)
        {
            if (args.NavigationMode != NavigationMode.New) SearchBox.Text = search.Text;
        }
        else if (args.Content is not HistoryPage)
        {
            SearchBox.Text = "";
        }
        ShowSelection();
    }

    private void OnBackRequested(TitleBar sender, object args)
    {
        if (Pages.CanGoBack) Pages.GoBack();
    }

    private void OnEditFolders(object sender, RoutedEventArgs args) => EditFolders();

    private void OnPaneToggleRequested(TitleBar sender, object args) => Navigation.IsPaneOpen = !Navigation.IsPaneOpen;

    private void OnSearchChanged(AutoSuggestBox sender, AutoSuggestBoxTextChangedEventArgs args)
    {
        if (args.Reason == AutoSuggestionBoxTextChangeReason.UserInput) Search(sender.Text);
    }

    private void OnSearchSubmitted(AutoSuggestBox sender, AutoSuggestBoxQuerySubmittedEventArgs args) => Search(args.QueryText);

    private void Search(string text)
    {
        if (Pages.Content is SearchPage page) page.Search(text);
        else if (text.Trim().Length > 0)
        {
            Open(typeof(SearchPage), text);
            SearchBox.Focus(FocusState.Programmatic); // Keep typing.
        }
    }

    private void OnBackShortcut(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        args.Handled = true;
        if (_isReady && Pages.CanGoBack) Pages.GoBack();
    }

    private void OnBackUpShortcut(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        args.Handled = true;
        if (Overview.CanBackUp) _ = Overview.BackUpAsync();
    }

    private void OnSearchShortcut(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        SearchBox.Focus(FocusState.Keyboard);
        args.Handled = true;
    }

    private void OnNoticeClosed(InfoBar sender, InfoBarClosedEventArgs args)
    {
        if (sender.DataContext is Notice notice) Session.Notices.Remove(notice);
    }

    private void OnShowRestored(object sender, RoutedEventArgs args)
    {
        if (sender is FrameworkElement { DataContext: Notice notice }) Files.ShowInExplorer(notice.Paths);
    }

    private void OnClosing(AppWindow sender, AppWindowClosingEventArgs args)
    {
        if (!CanHide()) return;
        args.Cancel = true;
        sender.Hide();
    }
}
