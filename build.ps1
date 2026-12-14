param(
    [switch]$SkipInstaller
)

$ErrorActionPreference = "Stop"

# Read version from Cargo.toml
$cargoToml = Get-Content -Raw "Cargo.toml"
if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
} else {
    throw "Could not read version from Cargo.toml"
}

Write-Host "=== Desktop Cat Rust Release Build v$Version ===" -ForegroundColor Cyan

# Run Rust tests before building release artifacts
cargo test
if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }

# Build both release binaries
cargo build --release --bins
if ($LASTEXITCODE -ne 0) { throw "cargo build --release --bins failed" }

$distRoot = "dist"
$appStage = Join-Path $distRoot "DesktopCat"
if (Test-Path $distRoot) { Remove-Item -Recurse -Force $distRoot }
New-Item -ItemType Directory -Force -Path $appStage | Out-Null

$catExeSrc = "target\release\DesktopCat.exe"
$seasonsExeSrc = "target\release\DesktopCat-SeasonsOnly.exe"
if (!(Test-Path $catExeSrc)) { throw "Missing $catExeSrc" }
if (!(Test-Path $seasonsExeSrc)) { throw "Missing $seasonsExeSrc" }

# Stage folder for Inno Setup & portable usage
Copy-Item $catExeSrc (Join-Path $appStage "DesktopCat.exe") -Force
Copy-Item $seasonsExeSrc (Join-Path $appStage "DesktopCat-SeasonsOnly.exe") -Force
if (Test-Path "assets") {
    Copy-Item "assets" (Join-Path $appStage "assets") -Recurse -Force
}

# Standalone release executables for manual GitHub Release
$catReleaseExe = Join-Path $distRoot "DesktopCat-Cat+Seasons-$Version.exe"
$seasonsReleaseExe = Join-Path $distRoot "DesktopCat-SeasonsOnly-$Version.exe"
Copy-Item $catExeSrc $catReleaseExe -Force
Copy-Item $seasonsExeSrc $seasonsReleaseExe -Force

Write-Host "Built standalone EXEs:" -ForegroundColor Green
Write-Host "  - $catReleaseExe"
Write-Host "  - $seasonsReleaseExe"

if (-not $SkipInstaller) {
    $isccCandidates = @(
        (Get-Command "iscc.exe" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
        "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
        "C:\Program Files\Inno Setup 6\ISCC.exe"
    ) | Where-Object { $_ -and (Test-Path $_) }

    $iscc = $isccCandidates | Select-Object -First 1
    if ($iscc) {
        Write-Host "Running Inno Setup ($iscc)..." -ForegroundColor Cyan
        & $iscc "/DAppVersion=$Version" "installer\mochi.iss"
        if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }

        $setupExe = Join-Path $distRoot "DesktopCat-Setup-$Version.exe"
        if (Test-Path $setupExe) {
            $hash = (Get-FileHash -Algorithm SHA256 $setupExe).Hash.ToLower()
            $shaLine = "$hash  DesktopCat-Setup-$Version.exe"
            Set-Content -Path "$setupExe.sha256" -Value $shaLine -Encoding Ascii
            Write-Host "Built Installer + SHA256: $setupExe" -ForegroundColor Green
        }
    } else {
        Write-Warning "Inno Setup 6 (ISCC.exe) not found; skipping installer."
    }
}
