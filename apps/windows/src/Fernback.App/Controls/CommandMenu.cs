using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;

namespace Fernback.App.Controls;

/// <summary>A right-click menu that's made when it opens.</summary>
internal sealed class CommandMenu
{
    private readonly MenuFlyout _menu = new() { MenuFlyoutPresenterStyle = (Style)Application.Current.Resources["ContextMenuStyle"] };

    public void Add(string text, string glyph, Action action, string shortcut = "")
    {
        var command = new MenuFlyoutItem { Text = text, Icon = new FontIcon { Glyph = glyph }, KeyboardAcceleratorTextOverride = shortcut };
        command.Click += (_, _) => action();
        _menu.Items.Add(command);
    }

    /// <summary>Opens at the pointer, or at the element for the keyboard.</summary>
    public void Show(FrameworkElement element, ContextRequestedEventArgs args)
    {
        args.Handled = true;
        if (args.TryGetPosition(element, out var point)) _menu.ShowAt(element, new FlyoutShowOptions { Position = point });
        else _menu.ShowAt(element);
    }
}
