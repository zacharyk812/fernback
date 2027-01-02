using Fernback.Core.Models;
using Microsoft.UI.Xaml;
using Microsoft.Windows.Storage.Pickers;

namespace Fernback.App.Windowing;

internal static class Files
{
    private const int MostWindows = 5;
    private static bool _hasShown;

    public static async Task<string?> PickFolderAsync(XamlRoot root, string title, string commit)
    {
        var picker = new FolderPicker(root.ContentIslandEnvironment.AppWindowId) { Title = title, CommitButtonText = commit };
        return (await picker.PickSingleFolderAsync())?.Path;
    }

    public static async Task RestoreAsync(XamlRoot root, Session session, IReadOnlyList<EntryItem> items)
    {
        if (items.Count > 0 && await PickFolderAsync(root, $"Choose where to restore {Session.NameOf(items)}", "Restore here") is { } folder)
            await session.RestoreAsync(items, folder);
    }

    /// <summary>Selects the files in File Explorer, with a window for each folder.</summary>
    public static void ShowInExplorer(IEnumerable<string> paths)
    {
        var folders = paths.GroupBy(path => Path.GetDirectoryName(path), StringComparer.OrdinalIgnoreCase).Take(MostWindows).ToArray();
        var isFirst = !_hasShown;
        _hasShown = true;
        // File Explorer can take a while to open, so it doesn't hold up the window.
        var thread = new Thread(() =>
        {
            Show();
            if (!isFirst) return;
            // The first File Explorer window since Windows started opens without selecting anything. Asking again selects the files in that window.
            Thread.Sleep(1500);
            Show();
        }) { IsBackground = true };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();

        void Show()
        {
            foreach (var folder in folders)
                if (folder.Key is not null) Native.ShowInFolder(folder.Key, [.. folder]);
        }
    }
}
