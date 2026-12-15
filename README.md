# Desktop Cat 🐾❄️ — Native Rust Edition (v6.0.1)

Dein kleines Desktop-Tamagotchi **Kylie** (+ 16 weitere Gefährten) für Windows — komplett auf **natives Rust** (`windows` + `tiny-skia` + `egui` + `rusqlite`) umgeschrieben, mit **Saison-Welt** für jede Jahreszeit und **lokalem Qwen 3.5 4B KI-Gehirn**!

## Zwei eigenständige Windows-Builds

1. **`DesktopCat-Cat+Seasons-6.0.1.exe`** — Das volle Desktop-Cat-Erlebnis (alle 17 Charaktere, 28 Accessoires, Tamagotchi-Pflege, Wollknäuel, Laserpointer, Polaroid-Fotobox, lokales Qwen 3.5 4B Gehirn **+** Saison-Welt; jederzeit umschaltbar zwischen *Katze + Welt*, *Nur Saison-Welt* oder *Nur Katze*).
2. **`DesktopCat-SeasonsOnly-6.0.1.exe`** — Schlanke Standalone-Version **nur für die Saison-Welt** (ohne Katze).

## Highlights

- **Pure Rust Native**: Kein Python, kein PyQt6 — eine einzige kompakte EXE, minimaler RAM-Verbrauch und 60-FPS-Layered-Windows.
- **Saison-Welt (alle Jahreszeiten & Events)**:
  - **Winter**: Bokeh- & Kristall-Schneeflocken, Schneeablagerung auf echten Fenster-Oberkanten & Taskleiste (DWM-Verdeckungserkennung), leuchtende Lichterketten, gelber **Schneepflug** mit Sprühbogen und baubarer 3-Stufen-**Schneemann**.
  - **Frühling**: Kirschblüten, Blüten-Bonsai & Frühlingsbrise.
  - **Sommer**: Glühwürmchen, warmer Strandsand & baubare Sandburg.
  - **Herbst**: Herbstlaub, fleißiger Igel & Kürbislaterne.
  - **Halloween**: Fledermäuse, lila Nebel, kleiner Besen-Geist & 3-stufiges Kürbis-Totem.
  - **Silvester**: Aufsteigende Feuerwerksraketen, Konfetti & klickbare Raketenkiste.
  - **Sternennacht**: Funkelnde Sterne, Sternschnuppen & Wunschglas.
- **Lokales Qwen 3.5 4B KI-Gehirn**:
  - 1-Klick-Installer in *Einstellungen → KI-Gehirn* lädt `llama-server` (Vulkan GPU + automatischem CPU-Fallback) und **Qwen 3.5 4B Q4_K_M** lokal herunter — 100 % offline, ohne API-Key und unbegrenzt!
  - Alternativ werden **Ollama** (`qwen3.5:4b`) und die **Google Gemini API** unterstützt.

## Selbst bauen (Lokal, Windows)

Voraussetzungen: Rust (`rustup`, MSVC `x86_64-pc-windows-msvc`), optional Inno Setup 6 für den Installer.

```powershell
# Unit-Tests + beide Release-EXEs (+ Setup-Installer, falls Inno Setup installiert ist)
.\build.ps1

# Ohne Installer
.\build.ps1 -SkipInstaller
```
