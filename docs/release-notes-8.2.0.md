# Desktop Cat 8.2.0 · Eine Setup-EXE & alle Betriebssysteme

## Windows: Eine einzige Setup-EXE
- Statt vieler Einzeldateien gibt es jetzt nur noch **eine Setup-EXE** (`DesktopCat-Setup-8.2.0.exe` + `.sha256` für den Auto-Updater und `install.ps1`).
- Veraltete Standalone-EXEs und `.patch`-Dateien wurden aus den Releases entfernt.

## Einstellungen (inkl. „Kein Schnee“) bleiben sicher erhalten
- `Config::save()` nutzt jetzt Retry + Direkt-Schreib-Fallback gegen Windows-/Antivirus-Dateisperren.
- Wenn Schnee/Partikel ausgeschaltet sind (`particles = false` oder `density = 0`), unterdrückt die Saison-Welt auch Live-Wetter-Niederschlag und Schneebank-Wachstum nach einem Update.
- Das Preset **„Aus“** in Chat, Menü und Saison-Zentrale deaktiviert Partikel jetzt konsequent mit.

## Neu: Alle gängigen Betriebssysteme
- **macOS (`DesktopCat-macOS-8.2.0.dmg`)**: Natives App-Bundle mit `install.sh` und eingebautem Auto-Updater.
- **Linux & Chromebook Linux (`DesktopCat-Linux-x86_64-8.2.0.tar.gz`)**: Natives eframe-Programm mit `install.sh` (inkl. Desktop-Starter).
- **ChromeOS / Browser-PWA**: Offlinefähige App mit automatischem Service-Worker-Update unter GitHub Pages.
- **Android APK (`DesktopCat-Android-8.2.0.apk`)**: Mit echter schwebender Floating-Katze und SHA-256-geprüftem In-App-Updater.
