param(
    [Parameter(Mandatory)][ValidateSet('patch','minor','major','check')][string]$Change,
    [string]$Title,
    [string]$Notes
)
$ErrorActionPreference = 'Stop'
$utf8 = [Text.UTF8Encoding]::new($false)
function Read-VersionFile([string]$Name) {
    [IO.File]::ReadAllText((Join-Path $PSScriptRoot $Name), $utf8)
}
$manifest = Read-VersionFile Cargo.toml
$current = [regex]::Match($manifest, '(?m)^version = "(\d+\.\d+\.\d+)"').Groups[1].Value
if (!$current) { throw 'Missing package version' }
$version = [version]$current
$next = switch ($Change) {
    patch { "$($version.Major).$($version.Minor).$($version.Build + 1)" }
    minor { "$($version.Major).$($version.Minor + 1).0" }
    major { "$($version.Major + 1).0.0" }
    check { $current }
}
$old = [regex]::Escape($current)
$patterns = @{
    'Cargo.toml' = '(?m)^version = "' + $old + '"'
    'Cargo.lock' = '(?m)^name = "desktop_cat"\r?\nversion = "' + $old + '"'
    'installer/mochi.iss' = '(?m)^#define AppVersion "' + $old + '"'
    'web/version.json' = '"version":\s*"' + $old + '"'
    'web/sw.js' = '(?m)^const CACHE_VERSION = "' + $old + '";'
    'web/app.js' = '(?m)^\s*const APP_VERSION = "' + $old + '";'
    'web/index.html' = 'id="appVersionBadge">v' + $old + '<'
    'README.md' = '(?m)(?:^# Desktop Cat .* · v|Was ist neu in |release-notes-|DesktopCat-(?:Setup|macOS|Linux-x86_64|Android)-)' + $old + '(?=\r?$|\?|\.md|\.exe|\.dmg|\.tar\.gz|\.apk)'
}
$files = @{}
foreach ($name in $patterns.Keys) {
    $body = Read-VersionFile $name
    $expected = if ($name -eq 'README.md') { 7 } else { 1 }
    if ([regex]::Matches($body, $patterns[$name]).Count -ne $expected) {
        throw "Version mismatch in $name (expected $current)"
    }
    $files[$name] = [regex]::Replace($body, $patterns[$name], {param($m) $m.Value.Replace($current, $next)})
}
$path = "docs/release-notes-$next.md"
if ($Change -eq 'check') {
    if (!(Read-VersionFile $path).StartsWith("# Desktop Cat $next ")) { throw 'Wrong release notes' }
    Write-Output "Desktop Cat $current OK"
    return
}
if (!$Title.Trim() -or !$Notes.Trim() -or $Title -match '[\r\n]') { throw 'Supply -Title and -Notes' }
if (Test-Path -LiteralPath (Join-Path $PSScriptRoot $path)) { throw "$path already exists" }
$files[$path] = "# Desktop Cat $next · $($Title.Trim())`n`n$($Notes.Trim())`n"
foreach ($name in $files.Keys) {
    [IO.File]::WriteAllText((Join-Path $PSScriptRoot $name), $files[$name], $utf8)
}
Write-Output "$current -> $next"
