param([Parameter(Mandatory)][string]$Iscc)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$script = Join-Path $PSScriptRoot 'mochi.iss'
$id = [guid]::NewGuid().ToString()
$qa = (New-Item -ItemType Directory -Path (Join-Path $env:TEMP "desktopcat-setup-qa-$id")).FullName
$app = Join-Path $qa 'app'
$uninstall = Join-Path $app 'unins000.exe'
Write-Host "QA logs: $qa"

function New-IsolatedSetup([string]$Version) {
    & $Iscc /Q /DReleaseBinaries "/DQaId=$id" "/DAppVersion=$Version" "/O$qa" $script
    if ($LASTEXITCODE -ne 0) { throw "ISCC failed with $LASTEXITCODE" }
    return (Get-Item -LiteralPath (Join-Path $qa "DesktopCat-QA-$id-$Version.exe")).FullName
}

function Invoke-IsolatedSetup([string]$Exe, [string]$Name, [string]$Block, [switch]$Release) {
    $log = Join-Path $qa "$Name.log"
    $options = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/NOCLOSEAPPLICATIONS',
        '/NORESTARTAPPLICATIONS', ('/LOG="' + $log + '"'))
    $reject = $Name -eq 'wrong-path'
    if ($reject) { $options += '/DIR="' + (Join-Path $qa 'forbidden') + '"' }
    $mutex = $null
    if ($Block) { $mutex = [Threading.Mutex]::new($false, "DesktopCatQa$Block-$id") }
    $timer = [Diagnostics.Stopwatch]::StartNew()
    try {
        $process = Start-Process -FilePath $Exe -ArgumentList $options -WorkingDirectory $qa -WindowStyle Hidden -PassThru
        if ($Release) {
            Start-Sleep -Seconds 2
            $mutex.Dispose()
            $mutex = $null
        }
        if (!$process.WaitForExit(90000)) { throw "$Name timed out" }
    } finally {
        if ($mutex) { $mutex.Dispose() }
    }
    $code = $process.ExitCode
    Write-Host "$Name returned $code after $($timer.ElapsedMilliseconds) ms"
    if ($Block -and !$Release) {
        if ($code -eq 0 -or $timer.ElapsedMilliseconds -lt 9900 -or
            !(Select-String -Quiet -LiteralPath $log -SimpleMatch 'mutex still held')) {
            throw "$Name failed to wait and reject"
        }
    } elseif ($reject) {
        if ($code -eq 0 -or (Test-Path -LiteralPath (Join-Path $qa 'forbidden'))) {
            throw 'Unexpected installation outside the QA app directory'
        }
    } elseif ($code -ne 0) { throw "$Name failed" }
}

function Assert-IsolatedPayload {
    $files = @{
        'DesktopCat.exe' = 'target\release\DesktopCat.exe'
        'DesktopCat-SeasonsOnly.exe' = 'target\release\DesktopCat-SeasonsOnly.exe'
        'LICENSE.txt' = 'LICENSE'
        'THIRD_PARTY_LICENSES.txt' = 'THIRD_PARTY_LICENSES.txt'
    }
    foreach ($asset in Get-ChildItem -LiteralPath (Join-Path $root 'assets') -Recurse -File) {
        $relative = $asset.FullName.Substring($root.Length + 1)
        $files[$relative] = $relative
    }
    foreach ($file in $files.Keys) {
        $expected = (Get-FileHash -LiteralPath (Join-Path $root $files[$file])).Hash
        if ((Get-FileHash -LiteralPath (Join-Path $app $file)).Hash -ne $expected) {
            throw "Hash mismatch: $file"
        }
    }
    if (!(Test-Path -LiteralPath $uninstall -PathType Leaf)) { throw 'No uninstaller' }
    Write-Host "$($files.Count) file hashes match"
}

function Test-InstalledPrograms([string]$Phase) {
    foreach ($name in 'DesktopCat', 'DesktopCat-SeasonsOnly') {
        $data = (New-Item -ItemType Directory -Path (Join-Path $qa "$Phase-$name")).FullName
        $start = [Diagnostics.ProcessStartInfo]::new((Join-Path $app "$name.exe"))
        $start.WorkingDirectory = $app
        $start.UseShellExecute = $false
        $start.WindowStyle = [Diagnostics.ProcessWindowStyle]::Hidden
        $start.EnvironmentVariables['DESKTOPCAT_SMOKE_TEST'] = '1'
        $start.EnvironmentVariables['DESKTOPCAT_TEST'] = '1'
        foreach ($key in 'DESKTOPCAT_DATA_DIR', 'APPDATA', 'LOCALAPPDATA', 'USERPROFILE', 'TEMP', 'TMP') {
            $start.EnvironmentVariables[$key] = $data
        }
        $process = [Diagnostics.Process]::Start($start)
        if (!$process.WaitForExit(30000) -or $process.ExitCode -ne 0) {
            throw "$Phase $name did not complete successfully"
        }
        $log = Get-Content -Raw -LiteralPath (Join-Path $data 'buddy.log')
        $seasons = if ($name -eq 'DesktopCat-SeasonsOnly') { 'true' } else { 'false' }
        $counts = 'story embedded: scenes=89 puzzles=35 letters=17 secrets=20 roles=19'
        if (!$log.Contains("seasons_only=$seasons, smoke_test=true") -or
            !$log.Contains('SMOKE_TEST_OK') -or !$log.Contains($counts)) {
            throw "$Phase $name smoke markers missing or embedded story counts changed"
        }
        Write-Host "$Phase $name SMOKE_TEST_OK, $counts"
    }
}

$first = New-IsolatedSetup '1.0.0'
$next = New-IsolatedSetup '1.0.1'
Invoke-IsolatedSetup $first 'wrong-path'
Invoke-IsolatedSetup $first 'install'
Assert-IsolatedPayload
Test-InstalledPrograms 'install'
$marker = Join-Path $app 'LICENSE.txt'
Set-Content -LiteralPath $marker -Value 'QA marker'
Invoke-IsolatedSetup $next 'busy-upgrade' 'Pet'
if ((Get-Content -LiteralPath $marker) -ne 'QA marker') { throw 'Blocked upgrade changed files' }
Invoke-IsolatedSetup $next 'upgrade' 'Pet' -Release
if (!(Select-String -Quiet -LiteralPath (Join-Path $qa 'upgrade.log') -SimpleMatch 'Will append to existing uninstall log')) {
    throw 'Upgrade did not reuse the existing uninstall log'
}
Assert-IsolatedPayload
Test-InstalledPrograms 'upgrade'
Invoke-IsolatedSetup $uninstall 'busy-uninstall' 'Seasons'
Assert-IsolatedPayload
Invoke-IsolatedSetup $uninstall 'uninstall'
$skipped = @(Select-String -LiteralPath (Join-Path $qa 'uninstall.log') -SimpleMatch "File doesn't exist. Skipping.")
if ($skipped.Count -ne 3) { throw 'Expected three skipped legacy uninstall entries' }
for ($i = 0; $i -lt 50 -and (Test-Path -LiteralPath $app); $i++) {
    Start-Sleep -Milliseconds 100
}
if (Test-Path -LiteralPath $app) { throw 'Files left behind after uninstall' }
Write-Host 'Isolated installer checks passed'
