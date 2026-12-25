# Desktop Cat 🐾❄️ für Windows · v8.1.0

Kylie lebt auf deinem Desktop. Kümmere dich um sie, richte ihr Haus ein und lerne 16 weitere Tiere kennen. In **„Kylie und die Post für später“** warten zwei Briefe auf ihre Zustellung. Öffne **Kylies Welt → Post**, um die Geschichte zu beginnen. Sie ist vollständig offline und ohne KI spielbar.

[Was ist neu in 8.1.0?](docs/release-notes-8.1.0.md)

## Installieren

Öffne PowerShell und führe diesen Befehl aus:

```powershell
irm https://raw.githubusercontent.com/Wenzlhumer-Oberhumer/DesktopCat/dev/install.ps1 | iex
```

Das Skript lädt den neuesten Release, prüft die SHA-256-Summe und installiert Desktop Cat ohne Adminrechte. Für ein Update beendest du Desktop Cat und führst den Befehl noch einmal aus. Dein Spielstand bleibt erhalten. Entfernen kannst du das Programm in den Windows-Einstellungen unter *Apps*.

## Windows-Varianten

- **`DesktopCat-Setup-8.1.0.exe`** installiert beide Programme. Beende vor einem Update auch eine separat laufende Saison-Welt.
- **`DesktopCat-Cat+Seasons-8.1.0.exe`** enthält Haustiere, Geschichte und Saison-Welt. Du kannst zwischen *Katze + Welt*, *Nur Saison-Welt* und *Nur Katze* wechseln.
- **`DesktopCat-SeasonsOnly-8.1.0.exe`** zeigt die Saison-Welt ohne Haustier.

## Highlights

- **Kylies Welt** liegt mit Haus und Dorf direkt auf dem Desktop. Die Geschichte bietet in zwei Staffeln 101 Szenen, 41 Rätsel, 17 Briefe und 20 Geheimnisse. Der Sandkasten hat eigene Tiere, Konten und Fortschritte.
- **Saison-Welt (alle Jahreszeiten & Events)**:
  - **Winter**: Bokeh- & Kristall-Schneeflocken, Schneeablagerung auf echten Fenster-Oberkanten & Taskleiste (DWM-Verdeckungserkennung), leuchtende Lichterketten, gelber **Schneepflug** mit Sprühbogen und baubarer 3-Stufen-**Schneemann**.
  - **Frühling**: Kirschblüten, Blüten-Bonsai & Frühlingsbrise.
  - **Sommer**: Glühwürmchen, warmer Strandsand & baubare Sandburg.
  - **Herbst**: Herbstlaub, fleißiger Igel & Kürbislaterne.
  - **Halloween**: Fledermäuse, lila Nebel, kleiner Besen-Geist & 3-stufiges Kürbis-Totem.
  - **Silvester**: Aufsteigende Feuerwerksraketen, Konfetti & klickbare Raketenkiste.
  - **Sternennacht**: Funkelnde Sterne, Sternschnuppen & Wunschglas.
- **Lokale KI** ist optional. Unter *Einstellungen → KI-Gehirn* kannst du Qwen, Gemma oder LFM auswählen. Für schwache Laptops gibt es zwei leichte Modelle unter 1 GB, die ohne Grafikkarte laufen. Der Leistungstest kann mehrere Gigabyte herunterladen und startet bei der Ersteinrichtung nur mit deiner Zustimmung.
- **Python-Helfer im Chat (Vorschau)** erstellt mit einem lokalen KI-Modell kleine Skripte, auf Wunsch mit einer React-Oberfläche. Prüfe den Code vor jeder Freigabe. Die Skripte laufen mit deinen Windows-Benutzerrechten.

## Selbst bauen (Lokal, Windows)

Für die Windows-Programme brauchst du Rust (`rustup`, MSVC `x86_64-pc-windows-msvc`) und für den Installer zusätzlich Inno Setup 6. Python und Node.js sind nur für den optionalen Helfer relevant.

```powershell
# Unit-Tests + beide Release-EXEs (+ Setup-Installer, falls Inno Setup installiert ist)
.\build.ps1

# Ohne Installer
.\build.ps1 -SkipInstaller
```

## Versionen

Nutze in PowerShell 7 für eine Korrektur `patch`, für eine neue Funktion `minor` und für eine inkompatible Änderung `major`. Der Befehl aktualisiert Paket, Lockdatei, Installer und README und legt die Versionsnotizen an.

```powershell
./version.ps1 minor -Title "Titel der Funktion" -Notes "Was sich für Spieler ändert."
./version.ps1 check
```

Erst ein neuer Tag im Format `vX.Y.Z` auf einem bereits nach `dev` oder `main` gepushten Commit startet die Veröffentlichung. CI und Release prüfen die Versionsangaben.
