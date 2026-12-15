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
        # Optional code signing (#24): set DC_SIGN_PFX (+ DC_SIGN_PFX_PASSWORD) or DC_SIGN_CMD to enable.
        if (Test-Path $setupExe) {
            $toSign = @($setupExe, $catReleaseExe, $seasonsReleaseExe)
            if ($env:DC_SIGN_CMD) {
                foreach ($f in $toSign) { & $env:DC_SIGN_CMD $f; if ($LASTEXITCODE -ne 0) { throw "signing failed: $f" } }
            } elseif ($env:DC_SIGN_PFX) {
                $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue | Select-Object -Last 1
                if (-not $signtool) { throw "signtool.exe not found (install Windows SDK)" }
                foreach ($f in $toSign) {
                    & $signtool.FullName sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /f $env:DC_SIGN_PFX /p $env:DC_SIGN_PFX_PASSWORD $f
                    if ($LASTEXITCODE -ne 0) { throw "signing failed: $f" }
                }
            }
        }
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

# Delta updates (#25): bsdiff patches from the previous release's exes to this build.
# The updater patches the installed exe and checks the result against <prefix>-<ver>.exe.sha256;
# any mismatch falls back to the full setup.
# ponytail: assumes the old release's standalone exe == what Setup installed (true while unsigned);
# if signing is enabled, sign the staged dist\DesktopCat exes too or patches will just fall back.
$repo = "Wenzlhumer-Oberhumer/DesktopCat"
$prev = $null
if (Get-Command gh -ErrorAction SilentlyContinue) {
    $prev = (gh release view --repo $repo --json tagName -q .tagName 2>$null)
}
if ($prev) { $prevVer = $prev.TrimStart('v', 'V') }
if ($prev -and $prevVer -ne $Version) {
    $oldDir = Join-Path $env:TEMP "dc-prev-$prevVer"
    if (Test-Path $oldDir) { Remove-Item -Recurse -Force $oldDir }
    gh release download $prev --repo $repo -D $oldDir -p "DesktopCat-Cat+Seasons-*.exe" -p "DesktopCat-SeasonsOnly-*.exe"
    foreach ($pair in @(@("DesktopCat-Cat+Seasons", "DesktopCat.exe"), @("DesktopCat-SeasonsOnly", "DesktopCat-SeasonsOnly.exe"))) {
        $prefix = $pair[0]
        $newExe = Join-Path $appStage $pair[1]
        $oldExe = Join-Path $oldDir "$prefix-$prevVer.exe"
        if (!(Test-Path $oldExe)) { Write-Warning "No $oldExe; skipping delta for $prefix"; continue }
        $patch = Join-Path $distRoot "$prefix-$prevVer-to-$Version.patch"
        $p = Start-Process -FilePath $catExeSrc -ArgumentList "--mkpatch", "`"$oldExe`"", "`"$newExe`"", "`"$patch`"" -Wait -PassThru -NoNewWindow
        if ($p.ExitCode -ne 0 -or !(Test-Path $patch)) { throw "mkpatch failed for $prefix" }
        $hash = (Get-FileHash -Algorithm SHA256 $newExe).Hash.ToLower()
        Set-Content -Path (Join-Path $distRoot "$prefix-$Version.exe.sha256") -Value "$hash  $prefix-$Version.exe" -Encoding Ascii
        Write-Host ("Delta patch {0}: {1:N0} KB" -f $patch, ((Get-Item $patch).Length / 1KB)) -ForegroundColor Green
    }
} else {
    Write-Host "No previous release found; skipping delta patches."
}
