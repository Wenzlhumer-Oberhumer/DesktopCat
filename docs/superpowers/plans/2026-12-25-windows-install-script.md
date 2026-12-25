# Windows-Installationsskript Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ein Befehl in PowerShell lädt den neuesten Desktop-Cat-Release, prüft ihn und installiert ihn ohne Adminrechte.

**Architecture:** `install.ps1` liest den neuesten stabilen Release über die GitHub-API, lädt Setup und SHA-256-Datei in einen eigenen Temp-Ordner und startet nach erfolgreicher Prüfung den vorhandenen Inno-Installer still. Ein Test ersetzt Netz, Registry und Programmstart durch PowerShell-Funktionen. Ein GitHub-Workflow installiert zusätzlich den echten Release auf einem Wegwerf-Runner.

**Tech Stack:** Windows PowerShell 5.1 und PowerShell 7, Inno Setup (vorhanden), GitHub Actions. Keine neuen Abhängigkeiten.

**Spec:** `docs/superpowers/specs/2026-12-25-cross-platform-design.md`, Etappe 1

## Global Constraints

- Läuft in Windows PowerShell 5.1 und PowerShell 7.
- Aufruf: `irm https://raw.githubusercontent.com/Wenzlhumer-Oberhumer/DesktopCat/dev/install.ps1 | iex`
- Nur stabile Releases von `Wenzlhumer-Oberhumer/DesktopCat`.
- Ohne passende SHA-256-Datei oder bei Abweichung wird nichts gestartet.
- Keine Adminrechte. Laufende Programme werden nie beendet, Spielstände nie angefasst.
- `install.ps1` enthält nur ASCII-Zeichen. PowerShell 5.1 liest Dateien ohne BOM sonst falsch. Meldungen auf Deutsch, so formuliert, dass sie ohne Umlaute auskommen.
- Kein `exit` im Skript: über `iex` würde es das Terminal des Nutzers schließen. Fehler per `throw`.
- Kein `Start-Process -Wait`: Es wartet auch auf Kylie, die der Installer startet.
- README-Text ohne neue Versionsnummern. `version.ps1 check` erwartet genau sechs.
- Arbeit auf dem Branch `feat/install-script`, nicht direkt auf `dev`.

## Review Focus

1. **Installer startet Kylie:** Das Skript endet trotzdem sofort. → Task 1 (`-Wait` lässt den Test scheitern), Task 2 (echter Lauf mit Zeitlimit)
2. **Kylie läuft noch:** verständliche Bitte zum Beenden, kein Download, kein Abschuss. → Task 1, Task 2
3. **GitHub nicht erreichbar oder Anfragelimit erreicht:** klare Meldung, nichts gestartet, Terminal bleibt offen. → Task 1
4. **Setup bricht ab:** Das Skript meldet einen Fehler statt Erfolg. → Task 1
5. **Update bei ausgeschaltetem Installer-Autostart:** Er kommt nicht zurück. → Task 1, Task 2

## Dateien

| Datei | Aufgabe |
|---|---|
| `install.ps1` (neu) | das Skript für Nutzer |
| `installer/test-install.ps1` (neu) | schneller Test ohne Netz und ohne Installation |
| `.github/workflows/ci.yml` | führt den Test in beiden PowerShell-Versionen aus |
| `.github/workflows/install-script.yml` (neu) | echte Installation auf einem Runner |
| `README.md` | Installationsanleitung |

---

### Task 1: Skript mit Test

**Files:**
- Create: `install.ps1`, `installer/test-install.ps1`
- Modify: `.github/workflows/ci.yml` (nach dem Schritt `./version.ps1 check`)

**Interfaces:**
- Consumes: Release-Dateien `DesktopCat-Setup-<Version>.exe` und `.sha256` (Inhalt `<hash>  <dateiname>`). Mutexe `MochiDesktopPetMutex` und `MochiSeasonsOnlyMutex`. Registry-Wert `Desktop Cat` unter `HKCU:\Software\Microsoft\Windows\CurrentVersion\Run`.
- Produces: `install.ps1` ohne Parameter. Erfolg endet mit einer Zeile, die `Desktop Cat <Version>` enthält. Fehler sind Ausnahmen mit den unten geprüften Texten.

- [ ] **Step 1: Branch anlegen**

```bash
git switch -c feat/install-script
```

- [ ] **Step 2: Test schreiben, `installer/test-install.ps1`**

```powershell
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
function Get-ItemProperty { if ($script:runValue) { [pscustomobject]@{ 'Desktop Cat' = 'x' } } }
# No -Wait parameter on purpose: using it must fail here.
function Start-Process([string]$FilePath, [string[]]$ArgumentList, [switch]$PassThru) {
    $script:started += , $ArgumentList
    $p = [pscustomobject]@{ Handle = 1; ExitCode = $script:exitCode }
    $p | Add-Member ScriptMethod WaitForExit { } -PassThru
}
function Assert([bool]$Ok, [string]$What) { if (!$Ok) { throw "FAILED: $What (error: $script:err)" } }
function Invoke-Case([hashtable]$Set = @{}) {
    $script:offline = $false; $script:missing = @(); $script:runValue = $false; $script:exitCode = 0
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

Invoke-Case @{ runValue = $true }
Assert (($started[0] -join ' ') -ceq "$base /MERGETASKS=autostart") 'existing autostart is kept'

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
```

- [ ] **Step 3: Test laufen lassen, er muss scheitern**

Run: `powershell -NoProfile -ExecutionPolicy Bypass -File installer/test-install.ps1`
Expected: Fehler, weil `install.ps1` nicht existiert.

- [ ] **Step 4: `install.ps1` schreiben**

Eine Funktion `Install-DesktopCat` ohne Parameter, am Dateiende aufgerufen. Darin lokal `$ErrorActionPreference = 'Stop'` und `$ProgressPreference = 'SilentlyContinue'` (der Fortschrittsbalken bremst Downloads in 5.1 stark). Reihenfolge:

1. Ist `$env:OS` nicht `Windows_NT`: `throw 'Dieses Skript braucht Windows.'`
2. Beide Mutexe mit `[Threading.Mutex]::TryOpenExisting` prüfen. Treffer wieder freigeben, dann `throw 'Bitte beende Desktop Cat und die Saison-Welt und starte den Befehl erneut.'`
3. `https://api.github.com/repos/Wenzlhumer-Oberhumer/DesktopCat/releases/latest` lesen. Fehler abfangen: `throw "GitHub ist nicht erreichbar: ..."` mit Ursache.
4. `tag_name` muss `^v\d+\.\d+\.\d+$` entsprechen. Beide Dateien mit exaktem Namen in `assets` suchen. Meldungen bei Fehlen: `Im Release fehlt das Setup.` und `Im Release fehlt die SHA-256-Datei.`
5. Neuer Ordner `desktopcat-<guid>` unter `[IO.Path]::GetTempPath()`, beide Dateien mit `Invoke-WebRequest -UseBasicParsing -OutFile` laden. Ab hier `try`/`finally`, das den Ordner löscht.
6. Der Inhalt der Prüfdatei muss ohne Zeilenende exakt `<hash>  <Setupname>` sein, Hash aus `Get-FileHash` klein geschrieben. Sonst `throw 'Die SHA-256-Summe stimmt nicht. Es wurde nichts installiert.'`
7. Den Registry-Wert `Desktop Cat` mit `Get-ItemProperty` lesen. Vorhanden: `/MERGETASKS=autostart`, sonst `/MERGETASKS=!autostart`.
8. `Start-Process -PassThru` mit den fünf Argumenten aus dem Test plus `/MERGETASKS`. Danach `$null = $p.Handle` (sonst fehlt in 5.1 der Exitcode) und `$p.WaitForExit()`. Exitcode ungleich 0: `throw "Das Setup ist fehlgeschlagen (Code $code)."`
9. `Write-Host "Desktop Cat <Version> ist installiert."` Kylie startet durch den Installer.

- [ ] **Step 5: Test laufen lassen, er muss bestehen**

Run: `powershell -NoProfile -ExecutionPolicy Bypass -File installer/test-install.ps1`
Expected: `install.ps1 checks passed`

- [ ] **Step 6: In die CI aufnehmen**

In `ci.yml` direkt nach `./version.ps1 check` zwei Schritte, beide `run: ./installer/test-install.ps1`, einer mit `shell: powershell`, einer mit `shell: pwsh`.

- [ ] **Step 7: Commit**

```bash
git add install.ps1 installer/test-install.ps1 .github/workflows/ci.yml
git commit -m "feat: add Windows install script"
```

### Task 2: Echte Installation auf einem Runner

**Files:**
- Create: `.github/workflows/install-script.yml`

**Interfaces:**
- Consumes: `install.ps1` aus Task 1 (keine Parameter, Fehlertext `Bitte beende`).
- Produces: Workflow `Install script`, von Hand und bei Änderungen an `install.ps1` startbar.

- [ ] **Step 1: Workflow schreiben**

Auslöser: `workflow_dispatch` sowie `push` und `pull_request` mit Pfaden `install.ps1` und `.github/workflows/install-script.yml`. `permissions: contents: read`, `runs-on: windows-latest`, `timeout-minutes: 15`. Checkout mit demselben gepinnten Commit wie in `ci.yml` und `persist-credentials: false`. Ein Schritt mit `shell: powershell`:

```powershell
$ErrorActionPreference = 'Stop'
$source = Get-Content -Raw install.ps1
$app = "$env:LOCALAPPDATA\Programs\Mochi\DesktopCat.exe"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$data = "$env:APPDATA\Mochi"
function Assert([bool]$Ok, [string]$What) { if (!$Ok) { throw "FAILED: $What" }; "ok: $What" }
function Test-Autostart { $null -ne (Get-ItemProperty $run -Name 'Desktop Cat' -ErrorAction SilentlyContinue) }
function Stop-Cat { Get-Process DesktopCat -ErrorAction SilentlyContinue | Stop-Process -Force -PassThru | Wait-Process }

Invoke-Expression $source
Assert (Test-Path $app) 'fresh install'
Assert (!(Test-Autostart)) 'fresh install leaves autostart off'
for ($i = 0; $i -lt 60 -and !(Test-Path "$data\config.json"); $i++) { Start-Sleep 1 }
Assert ($null -ne (Get-Process DesktopCat -ErrorAction SilentlyContinue)) 'Kylie runs while the script has returned'

$message = ''
try { Invoke-Expression $source } catch { $message = "$_" }
Assert ($message -match 'Bitte beende') 'running app blocks the update'
Assert ($null -ne (Get-Process DesktopCat -ErrorAction SilentlyContinue)) 'Kylie was not killed'

Stop-Cat
Set-Content "$data\qa-marker.txt" 'keep'
Invoke-Expression $source
Assert (!(Test-Autostart)) 'update keeps autostart off'
Assert ((Get-Content "$data\qa-marker.txt") -eq 'keep') 'update keeps player data'

Stop-Cat
Set-ItemProperty $run -Name 'Desktop Cat' -Value "`"$app`""
Invoke-Expression $source
Assert (Test-Autostart) 'update keeps autostart on'
Stop-Cat
```

- [ ] **Step 2: Commit**

```bash
git add .github/workflows/install-script.yml
git commit -m "ci: test the install script against the real release"
```

- [ ] **Step 3: Nach Zustimmung des Besitzers pushen und prüfen**

Run: `git push -u origin feat/install-script`, dann `gh run list --branch feat/install-script`
Expected: `Install script` erfolgreich, alle acht Zeilen beginnen mit `ok:`.

### Task 3: README

**Files:**
- Modify: `README.md` (neuer Abschnitt direkt vor `## Windows-Varianten`)

**Interfaces:**
- Consumes: die Aufrufzeile aus den Global Constraints.
- Produces: nichts für andere Tasks.

- [ ] **Step 1: Abschnitt einfügen**

````markdown
## Installieren

Öffne PowerShell und führe diesen Befehl aus:

```powershell
irm https://raw.githubusercontent.com/Wenzlhumer-Oberhumer/DesktopCat/dev/install.ps1 | iex
```

Das Skript lädt den neuesten Release, prüft die SHA-256-Summe und installiert Desktop Cat ohne Adminrechte. Für ein Update beendest du Desktop Cat und führst den Befehl noch einmal aus. Dein Spielstand bleibt erhalten. Entfernen kannst du das Programm in den Windows-Einstellungen unter *Apps*.
````

- [ ] **Step 2: Versionsprüfung laufen lassen**

`version.ps1` braucht PowerShell 7. Mit installiertem `pwsh`:

Run: `pwsh -NoProfile -File version.ps1 check`
Expected: `Desktop Cat 8.1.0 OK`

Ohne `pwsh` genügt lokal `git diff README.md`: Keine neue Zeile enthält eine Versionsnummer. Die CI führt die Prüfung bei jedem Push nach `dev` aus.

- [ ] **Step 3: Commit**

```bash
git add README.md
git commit -m "docs: explain the install command"
```

## Abschluss

Der Befehl aus der README funktioniert erst, wenn `install.ps1` auf `dev` liegt. Nach dem Merge einmal die öffentliche Adresse abrufen und mit der Datei im Repo vergleichen. Ein neuer App-Release ist nicht nötig.
