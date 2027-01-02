# Builds installer/out/Fernback-<version>-setup.exe. The version is the one in Directory.Build.props.
# You need the .NET SDK, Rust, Git for Windows, and Inno Setup 6.7.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location $PSScriptRoot

$compiler = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if (-not (Test-Path $compiler)) { throw 'Install Inno Setup 6.7 first: https://jrsoftware.org/isdl.php' }
$version = dotnet msbuild src/Fernback.App -getProperty:Version

& "$env:ProgramFiles\Git\bin\bash.exe" ../../scripts/fetch-restic.sh
$env:RUSTFLAGS = '-C target-feature=+crt-static' # So it needs no Visual C++ files on the PC.
try { cargo build --release --locked --manifest-path ../../agent/Cargo.toml } finally { $env:RUSTFLAGS = $null }

Remove-Item installer/app -Recurse -Force -ErrorAction Ignore # An old build's files don't belong in this one.
dotnet publish src/Fernback.App -o installer/app
& $compiler /Qp "/DVersion=$version" installer/fernback.iss
