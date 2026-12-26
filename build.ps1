param(
    [switch]$SkipInstaller,
    [string]$IsccPath,
    [switch]$Release
)

$ErrorActionPreference = "Stop"

if ($Release -and $SkipInstaller) { throw "A release requires an installer" }
if ((Get-Location).Path -ne $PSScriptRoot) { throw "Run build.ps1 from the project root" }

# Read version from Cargo.toml
$cargoToml = Get-Content -Raw "Cargo.toml"
if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
} else {
    throw "Could not read version from Cargo.toml"
}

if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Expected a numeric release version" }
if ($Release -and $env:GITHUB_REF -cne "refs/tags/v$Version") { throw "Tag must match Cargo.toml" }
Write-Host "=== Desktop Cat Rust Release Build v$Version ===" -ForegroundColor Cyan

# Run Rust tests before building release artifacts
cargo test --release --locked
if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }

# Build both release binaries
cargo build --locked --release --bins
if ($LASTEXITCODE -ne 0) { throw "cargo build --release --bins failed" }

$distRoot = "dist"
$appStage = Join-Path $distRoot "DesktopCat"
if (Test-Path -LiteralPath $distRoot) {
    $dist = Get-Item -LiteralPath $distRoot
    if ($dist.FullName -ne (Join-Path $PSScriptRoot 'dist') -or
        ($dist.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Unexpected dist directory" }
    Remove-Item -LiteralPath $dist.FullName -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $appStage | Out-Null

$catExeSrc = "target\release\DesktopCat.exe"
$seasonsExeSrc = "target\release\DesktopCat-SeasonsOnly.exe"
if (!(Test-Path $catExeSrc)) { throw "Missing $catExeSrc" }
if (!(Test-Path $seasonsExeSrc)) { throw "Missing $seasonsExeSrc" }

# Stage folder for Inno Setup (both modes bundled inside the ONE DesktopCat-Setup EXE)
Copy-Item $catExeSrc (Join-Path $appStage "DesktopCat.exe") -Force
Copy-Item $seasonsExeSrc (Join-Path $appStage "DesktopCat-SeasonsOnly.exe") -Force
if (Test-Path "assets") {
    Copy-Item "assets" (Join-Path $appStage "assets") -Recurse -Force
}

function Set-ReleaseSignature([string]$File) {
    if ($env:DC_SIGN_CMD) {
        & $env:DC_SIGN_CMD $File
    } elseif ($env:DC_SIGN_PFX) {
        $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue | Select-Object -Last 1
        if (-not $signtool) { throw "signtool.exe not found (install Windows SDK)" }
        & $signtool.FullName sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /f $env:DC_SIGN_PFX /p $env:DC_SIGN_PFX_PASSWORD $File
    } else { return }
    if ($LASTEXITCODE -ne 0) { throw "Signing failed: $File" }
}

if (-not $SkipInstaller) {
    $isccCandidates = @(
        (Get-Command "iscc.exe" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
        "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
        "C:\Program Files\Inno Setup 6\ISCC.exe"
    ) | Where-Object { $_ -and (Test-Path $_) }

    $iscc = if ($IsccPath) { (Get-Item -LiteralPath $IsccPath).FullName } else { $isccCandidates | Select-Object -First 1 }
    if ($iscc) {
        Set-ReleaseSignature (Join-Path $appStage 'DesktopCat.exe')
        Set-ReleaseSignature (Join-Path $appStage 'DesktopCat-SeasonsOnly.exe')
        Write-Host "Running Inno Setup ($iscc)..." -ForegroundColor Cyan
        & $iscc "/DAppVersion=$Version" "installer\mochi.iss"
        if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }

        $setupExe = Join-Path $distRoot "DesktopCat-Setup-$Version.exe"
        if (!(Test-Path -LiteralPath $setupExe -PathType Leaf)) { throw "Missing $setupExe" }
        Set-ReleaseSignature $setupExe
        Write-Host "Built single Windows Setup EXE: $setupExe" -ForegroundColor Green
    } elseif ($Release) {
        throw "ISCC.exe is required for releases"
    } else {
        Write-Warning "Inno Setup 6 (ISCC.exe) not found; skipping installer."
    }
}

# Keep only the single Setup EXE (+ release notes & .sha256 sidecars) in dist/ for clean releases.
if (Test-Path -LiteralPath $appStage) {
    Remove-Item -LiteralPath $appStage -Recurse -Force
}
if ($Release) {
    Copy-Item -LiteralPath "docs/release-notes-$Version.md" -Destination $distRoot
}
foreach ($file in Get-ChildItem -LiteralPath $distRoot -File) {
    if (!$file.Length) { throw "Empty file: $($file.Name)" }
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $file.FullName).Hash.ToLowerInvariant()
    Set-Content -LiteralPath "$($file.FullName).sha256" -Value "$hash  $($file.Name)" -Encoding Ascii
}
