using Fernback.App.Pages;
using Fernback.App.Windowing;
using Fernback.Core.Models;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;
using DispatcherQueuePriority = Microsoft.UI.Dispatching.DispatcherQueuePriority;

namespace Fernback.App.Controls;

/// <summary>Files and folders with their commands, for both browsing and search.</summary>
public sealed partial class EntryList : UserControl
{
    public EntryList() => InitializeComponent();

    public PageContext? Context { get; set; }

    /// <summary>The user opened a folder. Opening a file shows its versions.</summary>
    public event Action<EntryItem>? FolderOpened;

    /// <summary>One item is selected, or not anymore. The same item at another time doesn't count.</summary>
    public event Action<EntryItem?>? SelectionChanged;

    private IReadOnlyList<EntryItem> _entries = [];
    private bool _isShowing;
    private bool _focusesNext;

    /// <summary>In the order they're listed.</summary>
    private IReadOnlyList<EntryItem> Selected
    {
        get
        {
            var selected = Items.SelectedItems.OfType<EntryItem>().ToHashSet();
            return [.. _entries.Where(selected.Contains)];
        }
    }

    /// <summary>The selected item, if it's the only one.</summary>
    private EntryItem? Single => Items.SelectedItems is [EntryItem item] ? item : null;

    /// <summary>Puts the keyboard focus on the next files to show. Opening a folder would lose it.</summary>
    public void FocusNext() => _focusesNext = true;

    public void Show(IReadOnlyList<EntryItem> entries, string? select = null)
    {
        if (ReferenceEquals(_entries, entries)) return;
        var before = Single?.Entry.Path;
        HashSet<string> paths = select is null ? [.. Selected.Select(item => item.Entry.Path)] : [select];
        _isShowing = true;
        Items.ItemsSource = _entries = entries;
        foreach (var item in entries.Where(item => paths.Contains(item.Entry.Path))) Items.SelectedItems.Add(item); // Keep the place while moving through time.
        _isShowing = false;
        ShowCommands();
        if (select is not null && Single is { } single) Items.ScrollIntoView(single);
        if (_focusesNext && entries.Count > 0)
        {
            _focusesNext = false;
            DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () => Items.Focus(FocusState.Programmatic)); // Once the page is back.
        }
        if (Single?.Entry.Path != before) SelectionChanged?.Invoke(Single);
    }

    private void OnSelectionChanged(object sender, SelectionChangedEventArgs args)
    {
        if (_isShowing) return;
        ShowCommands();
        SelectionChanged?.Invoke(Single);
    }

    private void ShowCommands()
    {
        OpenButton.IsEnabled = Single is { IsFolder: true };
        RestoreButton.IsEnabled = Items.SelectedItems.Count > 0;
        HistoryButton.IsEnabled = Single is { IsFolder: false };
    }

    private void Open()
    {
        if (Single is not { } item) return;
        if (item.IsFolder) FolderOpened?.Invoke(item);
        else ShowHistory();
    }

    private async void Restore() => await Files.RestoreAsync(XamlRoot, Context!.Session, Selected);

    private async void RestoreToOriginalFolder() => await Context!.Session.RestoreAsync(Selected);

    private void ShowHistory()
    {
        if (Single is { IsFolder: false } item) Context!.Window.Open(typeof(HistoryPage), item);
    }

    private void OnDoubleTapped(object sender, DoubleTappedRoutedEventArgs args)
    {
        if ((args.OriginalSource as FrameworkElement)?.DataContext is EntryItem) Open();
    }

    private void OnPreviewKeyDown(object sender, KeyRoutedEventArgs args)
    {
        if (args.Key != VirtualKey.Enter || args.OriginalSource is not ListViewItem { Content: EntryItem focused }) return;
        args.Handled = true;
        if (!Items.SelectedItems.Contains(focused)) Items.SelectedItem = focused; // The keyboard focus can be on an item that isn't selected yet.
        Open();
    }

    private void OnContextRequested(UIElement sender, ContextRequestedEventArgs args)
    {
        if (args.OriginalSource is not FrameworkElement element) return;
        if ((element as ListViewItem)?.Content as EntryItem is not { } item)
        {
            if (element.DataContext is not EntryItem under) return;
            item = under;
        }
        if (!Items.SelectedItems.Contains(item)) Items.SelectedItem = item;

        var menu = new CommandMenu();
        if (Single is { IsFolder: true }) menu.Add("Open", "\uE8E5", Open);
        menu.Add("Restore", "\uE777", Restore, "Ctrl+Shift+R");
        menu.Add("Restore to original folder", "\uE8DE", RestoreToOriginalFolder);
        if (Single is { IsFolder: false }) menu.Add("Version history", "\uE81C", ShowHistory);
        menu.Show(element, args);
    }
}
