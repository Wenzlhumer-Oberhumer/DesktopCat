# Etappe 6 · Technik (Ziel 8.3.0) – Arbeitsstand 2026-12-27

Branch `feat/8.3.0`, noch nicht veröffentlicht.

Gebaut:
- Spielstand sichern und auf einem anderen PC einsetzen (`src/transfer.rs`), Mods reisen mit.
- Sparmodus und Ruhe bei Spielen (`src/power.rs`, cfg `power.mode`).
- Schriftgröße bis 200 %, Farben für Farbenblinde (`src/theme.rs`).
- Tastatur: Strg+Alt+D Menü, Strg+Alt+N nächstes Ding (`src/app/keys.rs`).
- Mods als reine Daten (`src/mods.rs`, Beispiel `examples/mods/teestunde`).
- Zehn Möbel neu gezeichnet, Einfedern und Wiegen (`src/windows/furniture*.rs`).
- Datenbankverbindung bleibt offen (`src/memory_store.rs`).

Offen vor dem Release:
- CPU-Last normal, sparend und ruhend messen und hier eintragen.
- Am echten Programm ansehen: neue Einstellungskarten, 200 % Schrift, Tastaturring; `--ignored`-Fenstertests.
- Start mit frischem und mit 8.2.0-Spielstand.
- `docs/mods.md` schreiben (`src/mods.rs` und die Mod-Karte verweisen auf das Format), Plan abhaken, WEITER.md.
- Tastaturbedienung auf restliche reine Mauswege prüfen.
- macOS/Linux/Android: erst die CI übersetzt diesen Stand.
- `version.ps1 minor`, Push auf dev, CI grün, Tag v8.3.0, Prüfsummen und Pages prüfen.
