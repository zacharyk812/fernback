# Opens the app in light, dark, and high contrast, and saves pictures of each page and for the website.
# It changes this account's Windows theme, so it only runs in CI.
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This changes your Windows theme. Run tests/Fernback.App.Smoke directly instead.' }

function Test-App([string]$Pictures, [string[]]$More = @()) {
    & smoke/Fernback.App.Smoke.exe publish/Fernback.exe "pictures/$Pictures" @More
    if ($LASTEXITCODE -ne 0) { $script:failed = $true }
}

$failed = $false
Set-DisplayResolution -Width 1920 -Height 1080 -Force
(New-Object -ComObject Shell.Application).MinimizeAll()
$themes = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
foreach ($more in @(), 'web') {
    foreach ($theme in @{ light = 1; dark = 0 }.GetEnumerator()) {
        Set-ItemProperty $themes AppsUseLightTheme $theme.Value
        Set-ItemProperty $themes SystemUsesLightTheme $theme.Value
        Test-App "$more/$($theme.Key)" $more
        Remove-Item Env:FERNBACK_AGENT -ErrorAction Ignore # Once is enough.
    }
}

Start-Process "$env:SystemRoot\Resources\Ease of Access Themes\hcblack.theme"
Start-Sleep 5
Get-Process SystemSettings -ErrorAction Ignore | Stop-Process
Test-App 'contrast' 'quick'
if ($failed) { exit 1 }
