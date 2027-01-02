using Fernback.App.Windowing;
using Fernback.Core.Models;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Navigation;

namespace Fernback.App.Pages;

public sealed partial class SetupPage : Page
{
    public SetupPage() => InitializeComponent();

    private SetupModel Model { get; set; } = null!;

    protected override void OnNavigatedTo(NavigationEventArgs args)
    {
        var context = (PageContext)args.Parameter;
        Model = new SetupModel(context.Session, (IPlaces)context.Argument!);
        Bindings.Update();
        NoDrives.Visibility = Ui.HideIf(Model.HasDrives);
        Drives.SelectedIndex = Model.HasDrives ? 0 : -1;
    }

    private void OnDriveChanged(object sender, SelectionChangedEventArgs args)
    {
        if (Drives.SelectedItem is DriveChoice drive) Model.Repo = drive.Repo;
    }

    private void OnFolderClick(object sender, RoutedEventArgs args) => Model.Refresh();

    private async void ChooseRepo()
    {
        if (await Files.PickFolderAsync(XamlRoot, "Choose where to keep your backup", "Keep it here") is not { } folder) return;
        Drives.SelectedIndex = -1;
        Model.Repo = Path.Combine(folder, "Fernback");
    }

    private async void AddFolder()
    {
        if (await Files.PickFolderAsync(XamlRoot, "Choose a folder to back up", "Back up this folder") is { } folder) Model.AddFolder(folder);
    }

    private async void Start()
    {
        var result = await StartAsync(useExisting: false);
        if (result == SetupResult.AlreadyExists && await ConfirmExistingAsync()) result = await StartAsync(useExisting: true);
        if (result != SetupResult.Done) return;
        Password.Password = "";
        Confirmation.Password = "";
    }

    private Task<SetupResult> StartAsync(bool useExisting) =>
        Model.StartAsync(Password.Password, Confirmation.Password, Understands.IsChecked == true, useExisting);

    private async Task<bool> ConfirmExistingAsync()
    {
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            RequestedTheme = ActualTheme,
            Title = "Use the backup that's already there?",
            Content = $"{Model.Repo} already has a backup. You can carry on with it if you know its password.\n\nOnly one computer can use a backup. If another computer still backs up here, choose another place instead.",
            PrimaryButtonText = "Use this backup",
            CloseButtonText = "Choose another place",
            DefaultButton = ContentDialogButton.Close,
            Style = (Style)Application.Current.Resources["DefaultContentDialogStyle"],
        };
        return await dialog.ShowAsync() == ContentDialogResult.Primary;
    }
}
