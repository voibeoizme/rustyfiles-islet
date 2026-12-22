# Local build of Rustyfiles + Islet (the only way it is built: no GitHub Actions).
# Run it from anywhere; by default it builds this repository and writes the packages to <repo>\dist (not in git).
# Usage: powershell -ExecutionPolicy Bypass -File packaging-islet\build.ps1 [-SkipTests] [-NoPull] [-NextOnly] [-ReleaseBuild] [-Release] [-Repo <path>] [-OutDir <path>]
param(
    [string]$Repo = (Split-Path -Parent $PSScriptRoot),
    [string]$OutDir = '',
    [switch]$SkipTests,
    [switch]$NoPull,
    [switch]$NextOnly,
    [switch]$ReleaseBuild,
    # the installer and the zip go up as a GitHub release (see the end)
    [switch]$Release
)
$ErrorActionPreference = 'Stop'
if ($NextOnly -and $Release) { throw 'GitHub releases require both applications.' }
$buildProfile = if ($ReleaseBuild -or $Release) { 'release' } else { 'fast' }
$binDir = "target/$buildProfile"
if (-not $OutDir) {
    $OutDir = Join-Path $Repo 'dist'
    if ($buildProfile -eq 'fast') { $OutDir = Join-Path $OutDir 'fast' }
    if ($NextOnly) { $OutDir = Join-Path $OutDir 'next-only' }
}
$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')
Set-Location $Repo

if (-not $NoPull) { git pull --ff-only; if ($LASTEXITCODE) { throw 'git pull failed' } }
$sha = (git rev-parse --short HEAD)

if (-not $SkipTests) {
    $testPackages = @('-p', 'rf-islet', '-p', 'islet-next')
    if (-not $NextOnly) { $testPackages += @('-p', 'rf-app') }
    cargo test --locked @testPackages
    if ($LASTEXITCODE) { throw 'cargo test failed' }
}
$packages = @('-p', 'islet-next')
if (-not $NextOnly) { $packages += @('-p', 'rf-app', '-p', 'rf-dialog', '-p', 'rf-shellguard', '-p', 'rf-elevate', '-p', 'rf-launcher') }
"Building $buildProfile ($sha) into $OutDir"
cargo build --profile $buildProfile --locked @packages
if ($LASTEXITCODE) { throw 'cargo build failed' }

$ver = (Select-String -Path crates/rf-islet/src/lib.rs -Pattern 'VERSION: &str = "([^"]+)"').Matches[0].Groups[1].Value
$name = "Rustyfiles-Islet-$ver"
New-Item -ItemType Directory $OutDir -Force | Out-Null
if (-not $NextOnly) {
    $stage = Join-Path $OutDir $name
    if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
    New-Item -ItemType Directory "$stage/current" -Force | Out-Null
    Copy-Item "$binDir/rustyfiles.exe", "$binDir/directlook.exe", "$binDir/rustyfiles-shellguard.exe", "$binDir/rustyfiles-elevated.exe", "$binDir/rustyfiles_dialog.dll", LICENSE "$stage/current"
    New-Item -ItemType File "$stage/.portable" | Out-Null
    Copy-Item packaging-islet/CHANGELOG.md, packaging-islet/GHI-CHU.md, packaging-islet/HUONG-DAN-ISLET.html, 'packaging-islet/Mo Rustyfiles.bat' $stage
    $zip = Join-Path $OutDir "$name.zip"
    if (Test-Path $zip) { Remove-Item $zip -Force }
    Compress-Archive -Path $stage -DestinationPath $zip
    Copy-Item packaging-islet/CHANGELOG.md (Join-Path $OutDir "$name-CHANGELOG.md") -Force
    "BUILT $zip (commit $sha)"
}

# Standalone Islet Next portable stage + zip
$isletName = "Islet-Next-$ver"
$isletStage = Join-Path $OutDir $isletName
if (Test-Path $isletStage) { Remove-Item $isletStage -Recurse -Force }
New-Item -ItemType Directory "$isletStage/current" -Force | Out-Null
Copy-Item "$binDir/islet.exe", LICENSE "$isletStage/current"
New-Item -ItemType File "$isletStage/.portable" | Out-Null
Copy-Item packaging-islet/CHANGELOG.md, packaging-islet/HUONG-DAN-ISLET.html, 'packaging-islet/Mo Islet Next.bat' $isletStage
$isletZip = Join-Path $OutDir "$isletName.zip"
if (Test-Path $isletZip) { Remove-Item $isletZip -Force }
Compress-Archive -Path $isletStage -DestinationPath $isletZip
"BUILT $isletZip (commit $sha)"

# The installer, as upstream rustyfiles makes its own (its release workflow): Velopack's vpk packs the same program files into a
# Setup.exe that installs per user in %LocalAppData%\rustyfiles, with Start menu and desktop shortcuts and an uninstaller, no admin
# rights. The pack id is upstream's ("rustyfiles"): the app's shortcuts, notifications and Open/Save DLL are made for it, and on a
# machine with upstream rustyfiles installed this one takes its place. Updates stay off (installer::UPDATES_FROM_UPSTREAM).
# vpk: dotnet tool install -g vpk --version 1.2.161 (the version of the velopack crate). Without it only the portable copy is made.
$setup = ''
$isletSetup = ''
if (Get-Command vpk -ErrorAction SilentlyContinue) {
    if (-not $NextOnly) {
        $appVer = (Select-String -Path Cargo.toml -Pattern '^version = "([^"]+)"').Matches[0].Groups[1].Value
        # (each Islet version is a newer package than the one before it: 1.1.2-islet.0.11.6 < 1.1.2-islet.0.11.7 < 1.1.3-islet...)
        $packVer = "$appVer-islet.$ver"
        $vpkOut = Join-Path $OutDir "velopack-$ver"
        if (Test-Path $vpkOut) { Remove-Item $vpkOut -Recurse -Force }
        # Velopack runs this command from the repo. Relative paths keep the template intact on Windows PowerShell even in paths with spaces.
        vpk pack -u rustyfiles -v $packVer -p "$stage/current" -e rustyfiles.exe -o $vpkOut --packTitle rustyfiles --packAuthors "Özer Güzel, Islet" -i crates/rf-app/assets/rustyfiles.ico -s crates/rf-app/assets/splash.gif --splashProgressColor "#ff6a1a" --signParallel 1 --signTemplate "powershell -NoProfile -ExecutionPolicy Bypass -File scripts/vpk-sign.ps1 $binDir/rustyfiles-launcher.exe {{file}}"
        if ($LASTEXITCODE) { throw 'vpk pack failed' }
        $setup = Join-Path $OutDir "$name-Setup.exe"
        Copy-Item (Join-Path $vpkOut 'rustyfiles-win-Setup.exe') $setup -Force
        Remove-Item $vpkOut -Recurse -Force
        "INSTALLER $setup"
    }

    $vpkIsletOut = Join-Path $OutDir "velopack-islet-$ver"
    if (Test-Path $vpkIsletOut) { Remove-Item $vpkIsletOut -Recurse -Force }
    vpk pack -u islet-next -v $ver -p "$isletStage/current" -e islet.exe -o $vpkIsletOut --packTitle "Islet Next" --packAuthors "Islet" -i crates/islet-next/assets/islet.ico
    if ($LASTEXITCODE) { throw 'vpk pack islet-next failed' }
    $isletSetup = Join-Path $OutDir "$isletName-Setup.exe"
    Copy-Item (Join-Path $vpkIsletOut 'islet-next-win-Setup.exe') $isletSetup -Force
    Remove-Item $vpkIsletOut -Recurse -Force
    "INSTALLER $isletSetup"
} else {
    "no vpk: the installer was not made (dotnet tool install -g vpk --version 1.2.161)"
}

# -Release: the installer and the portable zip go up as a GitHub release of this repository (tag islet-v<version>, the version's
# CHANGELOG entry as its notes), so they can be downloaded from GitHub. Only a build of a commit that is on GitHub and has nothing
# left uncommitted is released: what is downloaded is then exactly what the repository holds. The same version again replaces its
# files. Needs the GitHub CLI (gh), signed in.
if ($Release) {
    # (gh writes to stderr when a release is not there yet, and Windows PowerShell under 'Stop' took that line for an error and
    # ended the script: here each step's exit code is checked instead)
    $ErrorActionPreference = 'Continue'
    if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { throw 'release: the GitHub CLI (gh) is not installed' }
    if (git status --porcelain) { throw 'release: there are uncommitted changes; commit and push first' }
    $head = (git rev-parse HEAD)
    git fetch --quiet origin
    if (-not (git branch -r --contains $head)) { throw 'release: this commit is not on GitHub yet; push first' }
    $tag = "islet-v$ver"
    # the version's entry of the CHANGELOG: from its heading to the next one
    $lines = Get-Content packaging-islet/CHANGELOG.md -Encoding UTF8
    $start = ($lines | Select-String -Pattern "^## Islet $([regex]::Escape($ver)) " | Select-Object -First 1).LineNumber
    $notes = if ($start) {
        $rest = $lines[$start..($lines.Count - 1)]
        $end = ($rest | Select-String -Pattern '^## ' | Select-Object -First 1).LineNumber
        if ($end) { $rest[0..($end - 2)] } else { $rest }
    } else { @("Rustyfiles + Islet $ver") }
    $notesFile = Join-Path $OutDir "$name-release-notes.md"
    ($notes -join "`n").Trim() | Out-File -FilePath $notesFile -Encoding utf8
    $assets = @($zip, $isletZip)
    if ($isletSetup -and (Test-Path $isletSetup)) { $assets = @($isletSetup) + $assets }
    if ($setup -and (Test-Path $setup)) { $assets = @($setup) + $assets }
    gh release view $tag 2>&1 | Out-Null
    if ($LASTEXITCODE -eq 0) {
        gh release upload $tag @assets --clobber
    } else {
        gh release create $tag @assets --target $head --title "Rustyfiles + Islet & Islet Next $ver" --notes-file $notesFile
    }
    if ($LASTEXITCODE) { throw 'release: gh failed' }
    Remove-Item $notesFile -Force
    "RELEASED $tag"
}
