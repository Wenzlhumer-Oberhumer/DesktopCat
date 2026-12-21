# Installer-Prüfung für Desktop Cat

## Umfang und Ergebnis

Der erste Prüflauf verwendete die beiden vorhandenen Release-EXEs und die Paketversion `6.8.0` aus `Cargo.toml`. Das reguläre Setup unter `target/installer/DesktopCat-Setup-6.8.0.exe` wurde nur gebaut. Die Tests starteten ausschließlich eigene QA-Installer, beide installierten Programmvarianten im Testmodus und den zugehörigen Deinstaller unter `%TEMP%`. `dist` blieb unverändert.

| Prüfung | Beobachtung |
| --- | --- |
| Abweichendes Ziel per `/DIR` im temporären Verzeichnis | Exitcode 7, Ziel nicht angelegt |
| Erstinstallation der Testversion 1.0.0 | Exitcode 0, SHA-256 aller 22 Dateien identisch mit den Quellen |
| Desktop Cat und Saison-Welt nach Erstinstallation | Beide Starts mit Exitcode 0, korrekter Variante, `SMOKE_TEST_OK` und allen fünf erwarteten Story-Zahlen |
| Upgrade bei gehaltenem Test-Mutex der Katze | Nach zehn Sekunden Exitcode 1, Prüfmarke in der temporären Lizenz unverändert |
| Upgrade auf Testversion 1.0.1 bei Freigabe nach zwei Sekunden | Exitcode 0, vorhandenes Deinstallationsprotokoll weiterverwendet, alle 22 Prüfsummen stimmen wieder |
| Desktop Cat und Saison-Welt nach Upgrade | Beide Starts mit Exitcode 0, korrekter Variante, `SMOKE_TEST_OK` und allen fünf erwarteten Story-Zahlen |
| Deinstallation bei gehaltenem Saison-Mutex | Nach zehn Sekunden Exitcode 1, alle 22 Dateien und Deinstallationsprogramm erhalten |
| Deinstallation nach Freigabe | Exitcode 0, drei alte Befehlskennungen übersprungen, temporäres App-Verzeichnis entfernt |

Nach Installation und Upgrade startet das Skript die beiden installierten Programme aus dem App-Verzeichnis. Jeder Kindprozess erhält ein eigenes leeres Datenverzeichnis mit `DESKTOPCAT_SMOKE_TEST=1`, `DESKTOPCAT_TEST=1` und `DESKTOPCAT_DATA_DIR`. Auch `APPDATA`, `LOCALAPPDATA`, `USERPROFILE`, `TEMP` und `TMP` verweisen in diesem Prozess auf den Testordner. Jeder Start muss innerhalb von 30 Sekunden mit Exitcode 0 enden. Im neuen `buddy.log` prüft das Skript die passende Programmvariante, `SMOKE_TEST_OK` und die eingebetteten Inhalte mit 89 Szenen, 35 Rätseln, 17 Briefen, 20 Geheimnissen und 19 Rollen.

Die Versionsnummern 1.0.0 und 1.0.1 betreffen nur die QA-Installer. Beide enthalten dieselben aktuellen EXEs. Die gezielt geänderte Kopie von `LICENSE.txt` macht sichtbar, ob das Upgrade wirklich Dateien ersetzt. Jeder Lauf erstellt einen neuen Unterordner `%TEMP%\desktopcat-setup-qa-<GUID>` für Testpakete und Protokolle. Der Test verwendet `/VERYSILENT` und unterdrückt die Fortschrittsanzeige.

## Sicherheitsgrenzen und Updater

- `installer/mochi.iss` verwendet dieselben [AppMutex-Namen](https://jrsoftware.org/ishelp/topic_setup_appmutex.htm) wie `src/app.rs`. Setup und Deinstallation warten bis zu zehn Sekunden. Bei laufender Instanz brechen sie ab. Die Prüfung per [CheckForMutexes](https://jrsoftware.org/ishelp/topic_isxfunc_checkformutexes.htm) erfasst beide Varianten.
- Der Updater in `src/updater.rs` startet das Setup mit `/SILENT /SUPPRESSMSGBOXES /NORESTART /NOCLOSEAPPLICATIONS /NORESTARTAPPLICATIONS`. Nach erfolgreichem Prozessstart beendet sich Desktop Cat in `src/app/background.rs`. Dieser Aufruf bestätigt nur den Prozessstart. Ein später vom Installer abgelehntes Update meldet die beendete App nicht. Bei einer älteren App mit `/CLOSEAPPLICATIONS` schließt [CloseApplicationsFilterExcludes](https://jrsoftware.org/ishelp/topic_setup_closeapplicationsfilterexcludes.htm) alle Dateien von der Prüfung durch den Restart Manager aus.
- Alte Deinstallationsprotokolle können Befehle zum Beenden gleichnamiger Prozesse enthalten. Die drei bisherigen [RunOnceId](https://jrsoftware.org/ishelp/topic_runsection.htm)-Werte werden beim Upgrade erneut eingetragen. Das Ziel ist jeweils ein Verzeichnis, das Inno mit `skipifdoesntexist` als fehlende ausführbare Datei überspringt. Die Testprotokolle bestätigen nach zwei Installationen genau drei übersprungene Einträge.
- Die QA-Variante verwendet eine eigene App-ID, eigene Test-Mutexe und eine feste Zielprüfung. `CreateUninstallRegKey=no` deaktiviert den Deinstallationseintrag. Der Präprozessor entfernt Autostart, Verknüpfungen, Löschregeln für Altversionen, den automatischen Programmstart, Theme-Wiederherstellung und Zugriff auf persönliche Einstellungen. Diese Integrationen und der komplette Updateweg aus einer laufenden Altversion wurden daher nicht praktisch getestet.

## Wiederholung nach dem finalen EXE-Build

Im Projektstamm in PowerShell ausführen. Die beiden EXEs unter `target/release` und `assets` müssen während des Laufs unverändert bleiben. Der Schalter `/DReleaseBinaries` bezieht beide EXEs und Assets direkt aus ihren Quellverzeichnissen. Ohne diesen Schalter verwendet `build.ps1` wie bisher die vorbereiteten Dateien aus `dist/DesktopCat`.

Verwendet wurde das [offizielle Inno Setup 6.7.4](https://github.com/jrsoftware/issrc/releases/tag/is-6_7_4). Die Authenticode-Signatur von Pyrsys B.V. war gültig. SHA-256 des Downloads war `A549929319F9120716677C685535CA4671E4B937B5FDC87E2585F32D8EB30E8C`. Der Compiler wurde mit `/PORTABLE=1` in ein temporäres Verzeichnis entpackt. Nach einer Temp-Bereinigung muss `$iscc` auf eine verfügbare Kopie von ISCC.exe verweisen.

```powershell
$ErrorActionPreference = 'Stop'
$iscc = Join-Path $env:TEMP 'desktopcat-setup-qa-41d697d6-b29c-4204-a774-7daea44e077e\compiler\ISCC.exe'
$v = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if (!$v) { throw 'Keine Paketversion' }
$out = (New-Item -ItemType Directory -Force -Path 'target\installer').FullName
& $iscc /Q /DReleaseBinaries "/DAppVersion=$v" "/O$out" installer\mochi.iss
if ($LASTEXITCODE -ne 0) { throw 'ISCC fehlgeschlagen' }
Get-FileHash -LiteralPath (Join-Path $out "DesktopCat-Setup-$v.exe") | Format-List Hash,Path

# Ausschließlich die isolierte Variante ausführen
& .\installer\test-isolated.ps1 -Iscc $iscc
```
