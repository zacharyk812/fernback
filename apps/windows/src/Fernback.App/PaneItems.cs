using Fernback.Core.Models;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Fernback.App;

/// <summary>Navigation pane items for folders and backups, with a detail on the right.</summary>
internal static class PaneItems
{
    /// <summary>Shows these after an item. Reuses what's there, so the keyboard focus stays put.</summary>
    public static void Fill(IList<object> menu, object after, IReadOnlyList<object> targets, MenuFlyout? contextMenu = null)
    {
        var start = menu.IndexOf(after) + 1;
        for (var i = 0; i < targets.Count; i++)
        {
            if (start + i == menu.Count || menu[start + i] is not NavigationViewItem { Tag: FolderItem or BackupMoment }) menu.Insert(start + i, Create());
            var item = (NavigationViewItem)menu[start + i];
            if (!Equals(item.Tag, targets[i])) Show(item, targets[i], isFirst: i == 0);
            item.ContextFlyout = contextMenu;
        }
        while (start + targets.Count < menu.Count && menu[start + targets.Count] is NavigationViewItem { Tag: FolderItem or BackupMoment }) menu.RemoveAt(start + targets.Count);
    }

    private static NavigationViewItem Create()
    {
        var content = new Grid { ColumnSpacing = 8 };
        content.ColumnDefinitions.Add(new() { Width = new GridLength(1, GridUnitType.Star) });
        content.ColumnDefinitions.Add(new() { Width = GridLength.Auto });
        content.Children.Add(new TextBlock { TextTrimming = TextTrimming.CharacterEllipsis });
        var detail = new TextBlock { Style = (Style)Application.Current.Resources["SecondaryCaptionStyle"], VerticalAlignment = VerticalAlignment.Center };
        Grid.SetColumn(detail, 1);
        content.Children.Add(detail);
        return new NavigationViewItem { Content = content, HorizontalContentAlignment = HorizontalAlignment.Stretch, Icon = new FontIcon() };
    }

    private static void Show(NavigationViewItem item, object target, bool isFirst)
    {
        var (name, detail, glyph, tip) = target switch
        {
            FolderItem folder => (folder.Name, folder.Bytes, folder.Glyph, folder.Location),
            BackupMoment moment => (moment.Name, moment.When, isFirst ? "\uE823" : "\uE81C", $"Show your files as they were on {Format.FullDate(moment.Snapshot.Time)}"),
            _ => throw new ArgumentException("Only folders and backups go here.", nameof(target)),
        };
        item.Tag = target;
        item.SelectsOnInvoked = target is FolderItem;
        ((FontIcon)item.Icon).Glyph = glyph;
        var texts = ((Grid)item.Content).Children;
        ((TextBlock)texts[0]).Text = name;
        ((TextBlock)texts[1]).Text = detail;
        AutomationProperties.SetName(item, detail.Length > 0 ? $"{name}, {detail}" : name);
        ToolTipService.SetToolTip(item, tip);
    }
}
