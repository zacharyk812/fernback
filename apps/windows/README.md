# Fernback for Windows

The native Windows 11 app, made with WinUI 3 and .NET 10. **It's an early version.** Use the demo to look around.

## Try it

You need Windows and the [.NET 10 SDK](https://dotnet.microsoft.com/download).

```powershell
cd apps/windows
dotnet run --project src/Fernback.App -- --demo
```

`--demo=working`, `--demo=problem`, `--demo=setup`, and `--demo=offline` show other situations. The demo has made-up files and never touches yours. Without `--demo`, the app looks for the real agent.

## The installer

```powershell
./build-installer.ps1
```

This makes `installer/out/Fernback-<version>-setup.exe`. It needs the .NET SDK, Rust, Git for Windows, and [Inno Setup](https://jrsoftware.org/isdl.php) 6.7. CI builds it too: look for `windows-installer` in a run's artifacts. The version is the one in `Directory.Build.props`.

- **It isn't signed yet,** so Windows SmartScreen warns before it runs. To go on, choose **More info**, then **Run anyway**.
- It installs for one user, without administrator rights, and includes everything Fernback needs.
- `/VERYSILENT` installs without a window. To update, run a newer installer.
- Uninstalling keeps the backup, and Fernback's settings and password in `%LOCALAPPDATA%\Fernback`.

## Running in the background

Windows starts `Fernback.exe --background` at sign-in, from the list in **Settings > Apps > Startup**. The switch in Fernback's own settings is the same one. The app shows its notification area icon, starts the agent without a console window, and starts it again if it stops. If the app itself crashes, the agent carries on.

Closing the window changes nothing. **Quit Fernback** in the notification area stops the agent too, and says so first.

## How it fits together

| Folder | Job |
|---|---|
| `src/Fernback.Core` | Everything without a window: the agent client, the demo, and what each page shows. Runs on any OS |
| `src/Fernback.App` | The window, pages, notification area icon, and notifications |
| `tests/Fernback.Core.Tests` | Tests for the core, with a fake agent on a real named pipe, and with the real agent |
| `tests/Fernback.App.Smoke` | Opens the app, visits each page, saves pictures, and checks that Narrator can name every control. Also installs, updates, and uninstalls Fernback in CI |

```sh
dotnet test --project tests/Fernback.Core.Tests   # Mac, Linux, or Windows
```

Set `FERNBACK_AGENT` to a built agent and `FERNBACK_RESTIC` to restic to test with the real agent too.

## Choices

- **No MSIX.** `dotnet publish src/Fernback.App` makes a plain folder that includes .NET and the Windows App SDK, so the installer only has to copy files.
- **One dependency:** the WinUI part of the Windows App SDK. The full package adds AI libraries that Fernback doesn't use.
- **The notification area icon calls Win32 directly,** since WinUI has no control for it.
- **Sign-in uses the `Run` registry key,** not a service or a scheduled task. It needs no administrator rights, and it's the one that people can see and turn off in Windows.
- **The client checks that the pipe belongs to the same user** before sending anything, so another account can't pose as the agent and get the password.
- **The logo comes from `brand/`.** The icons in `Assets` are drawn from those files, with slightly bolder leaves at small sizes. The notification area icon has a version for light and dark taskbars.
- **"Protected" is decided in one place,** `StatusSummary.IsProtected`.
