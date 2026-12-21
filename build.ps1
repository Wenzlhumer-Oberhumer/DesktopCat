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

# Stage folder for Inno Setup & portable usage
Copy-Item $catExeSrc (Join-Path $appStage "DesktopCat.exe") -Force
Copy-Item $seasonsExeSrc (Join-Path $appStage "DesktopCat-SeasonsOnly.exe") -Force
if (Test-Path "assets") {
    Copy-Item "assets" (Join-Path $appStage "assets") -Recurse -Force
}

# Standalone release executables for GitHub Releases
$catReleaseExe = Join-Path $distRoot "DesktopCat-Cat+Seasons-$Version.exe"
$seasonsReleaseExe = Join-Path $distRoot "DesktopCat-SeasonsOnly-$Version.exe"
Copy-Item $catExeSrc $catReleaseExe -Force
Copy-Item $seasonsExeSrc $seasonsReleaseExe -Force

Write-Host "Built standalone EXEs:" -ForegroundColor Green
Write-Host "  - $catReleaseExe"
Write-Host "  - $seasonsReleaseExe"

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
        # Installed files, standalone downloads and delta targets must have identical bytes.
        Set-ReleaseSignature $catReleaseExe
        Set-ReleaseSignature $seasonsReleaseExe
        Copy-Item -LiteralPath $catReleaseExe -Destination (Join-Path $appStage 'DesktopCat.exe') -Force
        Copy-Item -LiteralPath $seasonsReleaseExe -Destination (Join-Path $appStage 'DesktopCat-SeasonsOnly.exe') -Force
        Write-Host "Running Inno Setup ($iscc)..." -ForegroundColor Cyan
        & $iscc "/DAppVersion=$Version" "installer\mochi.iss"
        if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }

        $setupExe = Join-Path $distRoot "DesktopCat-Setup-$Version.exe"
        if (!(Test-Path -LiteralPath $setupExe -PathType Leaf)) { throw "Missing $setupExe" }
        Set-ReleaseSignature $setupExe
    } elseif ($Release) {
        throw "ISCC.exe is required for releases"
    } else {
        Write-Warning "Inno Setup 6 (ISCC.exe) not found; skipping installer."
    }
}

# Build a patch for each corresponding executable in the latest stable release.
$repo = "Wenzlhumer-Oberhumer/DesktopCat"
$previous = $null
if (Get-Command gh -ErrorAction SilentlyContinue) {
    $json = gh release view --repo $repo --json tagName,assets 2>$null
    if ($LASTEXITCODE -eq 0) {
        $previous = $json | ConvertFrom-Json
    } elseif ($Release) {
        $stable = gh release list --repo $repo --exclude-drafts --exclude-pre-releases --limit 1 --json tagName
        if ($LASTEXITCODE -ne 0 -or ($stable | ConvertFrom-Json)) { throw "Cannot query latest stable release" }
    }
} elseif ($Release) {
    throw "GitHub CLI is required to discover previous releases"
}
if ($previous -and $previous.tagName -cmatch '^v([0-9]+\.[0-9]+\.[0-9]+)$' -and [version]$Matches[1] -lt [version]$Version) {
    $prevVer = $Matches[1]
    $oldDir = (New-Item -ItemType Directory -Path (Join-Path $env:TEMP ("dc-prev-" + [guid]::NewGuid()))).FullName
    foreach ($prefix in "DesktopCat-Cat+Seasons", "DesktopCat-SeasonsOnly") {
        $name = "$prefix-$prevVer.exe"
        if ($previous.assets.name -cnotcontains $name) { continue }
        gh release download $previous.tagName --repo $repo -D $oldDir -p $name
        if ($LASTEXITCODE -ne 0) { throw "Cannot download $name" }
        $oldExe = Join-Path $oldDir $name
        $expected = ($previous.assets | Where-Object name -CEQ $name).digest
        if ($expected -and "sha256:$((Get-FileHash -LiteralPath $oldExe).Hash)" -ne $expected) {
            throw "Unexpected digest for $name"
        }
        $newExe = Join-Path $distRoot "$prefix-$Version.exe"
        $patch = Join-Path $distRoot "$prefix-$prevVer-to-$Version.patch"
        $p = Start-Process -FilePath $catExeSrc -ArgumentList "--mkpatch", "`"$oldExe`"", "`"$newExe`"", "`"$patch`"" -Wait -PassThru -WindowStyle Hidden
        if ($p.ExitCode -ne 0 -or !(Test-Path -LiteralPath $patch)) { throw "mkpatch failed for $prefix" }
    }
}
if ($Release) {
    Copy-Item -LiteralPath "docs/release-notes-$Version.md" -Destination $distRoot
}
# Always hash the final bytes, including first releases with no delta base.
foreach ($file in Get-ChildItem -LiteralPath $distRoot -File) {
    if (!$file.Length) { throw "Empty file: $($file.Name)" }
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $file.FullName).Hash.ToLowerInvariant()
    Set-Content -LiteralPath "$($file.FullName).sha256" -Value "$hash  $($file.Name)" -Encoding Ascii
}
