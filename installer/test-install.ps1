# Checks install.ps1 without network, registry changes or a real installation.
# Close Desktop Cat first: the script refuses to run beside it.
$ErrorActionPreference = 'Stop'
$source = Get-Content -Raw -LiteralPath (Join-Path (Split-Path -Parent $PSScriptRoot) 'install.ps1')
$setup = 'DesktopCat-Setup-9.9.9.exe'

function Invoke-RestMethod {
    if ($script:offline) { throw 'offline' }
    $names = @($setup, "$setup.sha256") | Where-Object { $_ -notin $script:missing }
    [pscustomobject]@{
        tag_name = 'v9.9.9'
        assets = @($names | ForEach-Object { [pscustomobject]@{ name = $_; browser_download_url = "https://test.invalid/$_" } })
    }
}
function Invoke-WebRequest([string]$Uri, [string]$OutFile, [switch]$UseBasicParsing) {
    $script:folder = Split-Path -Parent $OutFile
    if ($Uri.EndsWith('.sha256')) { [IO.File]::WriteAllText($OutFile, "$($script:hash)  $setup`r`n") }
    else { [IO.File]::WriteAllText($OutFile, 'fake setup') }
}
function Get-ItemProperty($Path, [string[]]$Name) { if ($Name -contains $script:runValue) { [pscustomobject]@{ $script:runValue = 'x' } } }
# No -Wait parameter on purpose: using it must fail here.
function Start-Process([string]$FilePath, [string[]]$ArgumentList, [switch]$PassThru) {
    if ($args) { throw "unexpected Start-Process arguments: $args" }
    $script:started += , $ArgumentList
    $p = [pscustomobject]@{ Handle = 1; ExitCode = $script:exitCode }
    $p | Add-Member ScriptMethod WaitForExit { } -PassThru
}
function Assert([bool]$Ok, [string]$What) { if (!$Ok) { throw "FAILED: $What (error: $script:err)" } }
function Invoke-Case([hashtable]$Set = @{}) {
    $script:offline = $false; $script:missing = @(); $script:runValue = ''; $script:exitCode = 0
    $sha = [Security.Cryptography.SHA256]::Create()
    $script:hash = -join ($sha.ComputeHash([Text.Encoding]::ASCII.GetBytes('fake setup')) | ForEach-Object { $_.ToString('x2') })
    $script:started = @(); $script:folder = $null; $script:err = $null
    foreach ($k in $Set.Keys) { Set-Variable -Scope Script -Name $k -Value $Set[$k] }
    $ErrorActionPreference = 'Continue'
    try { $script:out = Invoke-Expression $source 6>&1 | Out-String } catch { $script:err = "$_" }
    Assert ($ErrorActionPreference -eq 'Continue') 'caller preferences stay untouched'
    Assert (!$script:folder -or !(Test-Path -LiteralPath $script:folder)) 'temp folder is removed'
}

Assert ($source -cnotmatch '[^\x00-\x7F]') 'ASCII only'
Assert ($source -notmatch '(?m)^\s*exit\b') 'no exit'

$base = '/SILENT /SUPPRESSMSGBOXES /NORESTART /NOCLOSEAPPLICATIONS /NORESTARTAPPLICATIONS'
Invoke-Case
Assert (!$err -and $started.Count -eq 1) 'valid release installs once'
Assert (($started[0] -join ' ') -ceq "$base /MERGETASKS=!autostart") 'autostart is off by default'
Assert ($out -match 'Desktop Cat 9\.9\.9') 'reports the version'

Invoke-Case @{ runValue = 'Desktop Cat' }
Assert (($started[0] -join ' ') -ceq "$base /MERGETASKS=autostart") 'existing autostart is kept'

Invoke-Case @{ runValue = 'Mochi' }
Assert (($started[0] -join ' ') -ceq "$base /MERGETASKS=autostart") 'legacy Mochi autostart is kept'

Invoke-Case @{ hash = '0' * 64 }
Assert ($err -match 'SHA-256' -and !$started) 'wrong hash starts nothing'

Invoke-Case @{ missing = @("$setup.sha256") }
Assert ($err -match 'SHA-256' -and !$started) 'missing hash file starts nothing'

Invoke-Case @{ missing = @($setup) }
Assert ($err -match 'Setup' -and !$started) 'missing setup starts nothing'

Invoke-Case @{ offline = $true }
Assert ($err -match 'GitHub' -and !$started) 'offline explains itself'

Invoke-Case @{ exitCode = 1 }
Assert ($err -match 'Setup.*1') 'failed setup is an error'

foreach ($name in 'MochiDesktopPetMutex', 'MochiSeasonsOnlyMutex') {
    $mutex = [Threading.Mutex]::new($false, $name)
    try { Invoke-Case } finally { $mutex.Dispose() }
    Assert ($err -match 'Bitte beende' -and !$started -and !$folder) "$name blocks before any download"
}
'install.ps1 checks passed'
