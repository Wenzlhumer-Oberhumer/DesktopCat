# Etappe 6 · Technik (8.3.0)

## Wo etwas liegt

| Teil | Datei |
| --- | --- |
| Spielstand sichern, prüfen, einsetzen, Mods mitnehmen | `src/transfer.rs` |
| Sparmodus und Ruhe (cfg `power.mode`: auto, on, off) | `src/power.rs`, Umschalten in `src/app/world.rs` |
| Schriftgröße (cfg `ui.scale`), Farben für Farbenblinde (cfg `ui.colorblind`) | `src/theme.rs` |
| Desktop per Tastatur | `src/app/keys.rs` |
| Mods als reine Daten, Format in [mods.md](mods.md) | `src/mods.rs`, Beispiel `examples/mods/teestunde` |
| Möbel, Einfedern, Wiegen | `src/windows/furniture_art.rs`, `src/windows/furniture.rs` |

## Tastatur

Erreichbar sind Kylie, Post, Notizzettel, Möbel, Körbchen, Wollknäuel, Spielzeug, Schneeball, Seifenblasen, Begleiter, Fundstücke, Saison-Objekte und alle Kärtchen. Im Dorf steht jede Stelle, die man anklicken kann, auch als Knopf auf dem Kärtchen. Menüpunkte im Infobereich stehen auch in Kylies Menü.

Bewusst nur mit der Maus: der Laserpointer und der Wind in den Flocken, denn beide folgen dem Mauszeiger. Streicheln geht ohne Maus über Kylies Welt.

## Gemessene CPU-Last

Release-Build 8.3.0 mit einem Spielstand aus 8.2.0, Winter mit Flocken, KI aus, je 10 Sekunden nach dem Start. Angaben in Prozent eines Kerns:

| | Volle Bewegung | Sparmodus | Ruhe (alles ausgeblendet) |
| --- | --- | --- | --- |
| `gfx.gpu` an (Standard) | 1,7 % | 0,8 % | 0,0 % |
| `gfx.gpu` aus | 4,7 % | 2,0 % | – |

Gemessen am 27.12.2026 auf einem schnellen Desktop-PC in einer getrennten Remote-Sitzung. Aussagekräftig ist das Verhältnis: Der Sparmodus braucht weniger als die Hälfte. Mit früheren Werten (8.0.0) lässt sich das nicht vergleichen.

## Prüfen

- `cargo test --lib windows_dialog_screens -- --ignored` zeichnet jede Dialogseite nach `target/qa-native`, auch mit 200 % Schrift und Farben für Farbenblinde. Dafür braucht es kein Fenster und kein OpenGL.
- Zum Messen und Ansehen immer eine Kopie eines Spielstands mit `DESKTOPCAT_DATA_DIR` und dazu `DESKTOPCAT_TEST=1`. **Nie ein leeres Profil hart beenden:** Es stellt Hintergrundbild und Akzentfarbe um und setzt sie erst beim normalen Beenden zurück.

## Offen

- Messung auf einem echten schwachen Laptop.
- Am echten Bildschirm (2880×1620) am 28.12.2026 angesehen: Tastaturrahmen, Schieben und Füttern per Taste, Menü, Einstellungen, 200 % Schrift, Spielstand sichern. Die Korrekturen aus 8.3.1 (Größe der Möbel und des Körbchens, Namensschild am Rand) sind nur durch Tests und Bilder geprüft.
- macOS, Linux und Android nur über CI (Bau und kurzer Start).
- Gegenprüfung durch einen zweiten Agenten.
