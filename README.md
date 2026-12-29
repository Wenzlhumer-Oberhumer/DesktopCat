# Desktop Cat 🐾❄️ · v8.5.1

Kylie lebt auf deinem Desktop — jetzt für **Windows**, **macOS**, **Linux / Chromebook (Linux)**, **Android** und als **ChromeOS / Browser-PWA**. Die vollständige Desktop-Welt mit Dorf und Post gibt es unter Windows. Du kannst sie offline und ohne KI spielen.

| Funktion | Windows | macOS und Linux | Android | Browser |
|---|---|---|---|---|
| Begleiter, Füttern, Streicheln | Ja | Ja | Ja | Ja |
| Darstellung | Auf dem Desktop | App-Fenster | App und schwebendes Tier | Browserfenster |
| Kylies Welt und Post | Ja | Im App-Fenster | – | – |
| Dorf direkt auf dem Desktop | Ja | – | – | – |
| Lokaler KI-Chat | Ja | Lokale Wetterbefehle | – | – |
| Spielstand | Lokal | Lokal | App-Speicher | Browserprofil |

Android und Browser sind kompakte Begleiter. Es gibt keine automatische Synchronisierung zwischen Geräten. Das Löschen der Websitedaten kann den Browser-Spielstand entfernen.

[Was ist neu in 8.5.1?](docs/release-notes-8.5.1.md)

## Installieren & Updaten

### Windows (eine Setup-EXE)

Öffne PowerShell und führe diesen Befehl aus — oder lade **`DesktopCat-Setup-8.5.1.exe`** direkt aus den Releases:

```powershell
irm https://raw.githubusercontent.com/Wenzlhumer-Oberhumer/DesktopCat/dev/install.ps1 | iex
```

Das Setup enthält sowohl *Katze + Saison-Welt* als auch *Nur Saison-Welt*. Alle deine Einstellungen (inkl. *„Kein Schnee / Partikel aus“*) bleiben bei jedem Update automatisch erhalten.

### macOS

Lade **`DesktopCat-macOS-8.5.1.dmg`** oder installiere per Terminal (inkl. Auto-Update-Prüfung):

```sh
curl -fsSL https://raw.githubusercontent.com/Wenzlhumer-Oberhumer/DesktopCat/dev/install.sh | sh
```

### Linux & Chromebook (Linux / Crostini)

Lade **`DesktopCat-Linux-x86_64-8.5.1.tar.gz`** oder nutze dasselbe Installationsskript:

```sh
curl -fsSL https://raw.githubusercontent.com/Wenzlhumer-Oberhumer/DesktopCat/dev/install.sh | sh
```

### Android & ChromeOS

- **Android-App (APK)**: **`DesktopCat-Android-8.5.1.apk`** mit echter schwebender Floating-Katze und integriertem SHA-256-Auto-Updater.
- **Chrome / Chromebook PWA**: https://wenzlhumer-oberhumer.github.io/DesktopCat/ — einfach im Browser auf *„Als App installieren“* klicken. Updates kommen automatisch per Service Worker.

## Highlights

- **Aufgeräumtes Release**: Eine einzige Windows-Setup-EXE statt unübersichtlicher Einzel-EXEs und `.patch`-Dateien.
- **Einstellungen bleiben erhalten**: „Kein Schnee“ / „Partikel aus“ wird zuverlässig gespeichert, beim Update beibehalten und nicht durch Wetter-Niederschlag überschrieben.
- **Plattformübergreifend**: Native Builds für Windows, macOS, Linux/Chromebook, plus Android APK mit Floating-Overlay und offlinefähige Chrome-PWA.
- **Kylies Welt & Saison-Welt**: Haus & Dorf auf dem Desktop, Geschichte (101 Szenen, 41 Rätsel, 17 Briefe, 20 Geheimnisse), Winter/Frühling/Sommer/Herbst/Halloween/Silvester/Sternennacht, Schneepflug, Lichterketten, Seifenblasen- & Schneeball-Minispiele und Notizzettel.
- **Lokale KI (optional)**: Qwen, Google Gemma & LFM direkt auf deinem PC mit automatischer Modell-Optimierung.

## Selbst bauen (Lokal, Windows)

```powershell
# Unit-Tests + beide Release-EXEs + einzelne Setup-EXE
.\build.ps1

# Ohne Installer
.\build.ps1 -SkipInstaller
```

## Versionen

```powershell
./version.ps1 minor -Title "Titel der Funktion" -Notes "Was sich für Spieler ändert."
./version.ps1 check
```
