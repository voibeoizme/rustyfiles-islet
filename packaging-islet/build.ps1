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
Copy-Item packaging-islet/CHANGELOG.md, packaging-islet/GHI-CHU.md, 'packaging-islet/Mo Rustyfiles.bat' $stage
$zip = Join-Path $OutDir "$name.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path $stage -DestinationPath $zip
Copy-Item packaging-islet/CHANGELOG.md (Join-Path $OutDir "$name-CHANGELOG.md") -Force
"BUILT $zip (commit $sha)"
