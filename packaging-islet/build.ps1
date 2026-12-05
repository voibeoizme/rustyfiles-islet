# Local build of Rustyfiles + Islet (the same steps as .github/workflows/build.yml, without the GitHub upload/release).
# Run it from anywhere; by default it builds this repository and writes the packages to <repo>\dist (not in git).
# Usage: powershell -ExecutionPolicy Bypass -File packaging-islet\build.ps1 [-SkipTests] [-NoPull] [-Repo <path>] [-OutDir <path>]
param(
    [string]$Repo = (Split-Path -Parent $PSScriptRoot),
    [string]$OutDir = '',
    [switch]$SkipTests,
    [switch]$NoPull
)
$ErrorActionPreference = 'Stop'
if (-not $OutDir) { $OutDir = Join-Path $Repo 'dist' }
$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')
Set-Location $Repo

if (-not $NoPull) { git pull --ff-only; if ($LASTEXITCODE) { throw 'git pull failed' } }
$sha = (git rev-parse --short HEAD)

if (-not $SkipTests) {
    cargo test -p rf-app
    if ($LASTEXITCODE) { throw 'cargo test failed' }
}
cargo build --release -p rf-app -p rf-dialog -p rf-shellguard
if ($LASTEXITCODE) { throw 'cargo build failed' }

$ver = (Select-String -Path crates/rf-app/src/islet/mod.rs -Pattern 'VERSION: &str = "([^"]+)"').Matches[0].Groups[1].Value
$name = "Rustyfiles-Islet-$ver"
New-Item -ItemType Directory $OutDir -Force | Out-Null
$stage = Join-Path $OutDir $name
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory "$stage/current" -Force | Out-Null
Copy-Item target/release/rustyfiles.exe, target/release/directlook.exe, target/release/rustyfiles-shellguard.exe, target/release/rustyfiles_dialog.dll, LICENSE "$stage/current"
New-Item -ItemType File "$stage/.portable" | Out-Null
Copy-Item packaging-islet/CHANGELOG.md, packaging-islet/GHI-CHU.md, packaging-islet/HUONG-DAN-ISLET.html, 'packaging-islet/Mo Rustyfiles.bat' $stage
$zip = Join-Path $OutDir "$name.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path $stage -DestinationPath $zip
Copy-Item packaging-islet/CHANGELOG.md (Join-Path $OutDir "$name-CHANGELOG.md") -Force
"BUILT $zip (commit $sha)"

# The installer, as upstream rustyfiles makes its own (its release workflow): Velopack's vpk packs the same program files into a
# Setup.exe that installs per user in %LocalAppData%\rustyfiles, with Start menu and desktop shortcuts and an uninstaller, no admin
# rights. The pack id is upstream's ("rustyfiles"): the app's shortcuts, notifications and Open/Save DLL are made for it, and on a
# machine with upstream rustyfiles installed this one takes its place. Updates stay off (installer::UPDATES_FROM_UPSTREAM).
# vpk: dotnet tool install -g vpk --version 1.2.161 (the version of the velopack crate). Without it only the portable copy is made.
if (Get-Command vpk -ErrorAction SilentlyContinue) {
    $appVer = (Select-String -Path Cargo.toml -Pattern '^version = "([^"]+)"').Matches[0].Groups[1].Value
    # (each Islet version is a newer package than the one before it: 1.1.2-islet.0.11.6 < 1.1.2-islet.0.11.7 < 1.1.3-islet...)
    $packVer = "$appVer-islet.$ver"
    $vpkOut = Join-Path $OutDir "velopack-$ver"
    if (Test-Path $vpkOut) { Remove-Item $vpkOut -Recurse -Force }
    vpk pack -u rustyfiles -v $packVer -p "$stage/current" -e rustyfiles.exe -o $vpkOut --packTitle rustyfiles --packAuthors "Özer Güzel, Islet" -i crates/rf-app/assets/rustyfiles.ico -s crates/rf-app/assets/splash.gif --splashProgressColor "#ff6a1a"
    if ($LASTEXITCODE) { throw 'vpk pack failed' }
    $setup = Join-Path $OutDir "$name-Setup.exe"
    Copy-Item (Join-Path $vpkOut 'rustyfiles-win-Setup.exe') $setup -Force
    Remove-Item $vpkOut -Recurse -Force
    "INSTALLER $setup"
} else {
    "no vpk: the installer was not made (dotnet tool install -g vpk --version 1.2.161)"
}
