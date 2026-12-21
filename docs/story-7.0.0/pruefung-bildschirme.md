# Bildschirmgrößen und Dialoge · 7.0.0

**Ergebnis.** Alle sieben Tests unter `dialogs::screen_tests` bestanden auf Deutsch und in einem separaten englischen Prozess mit `DESKTOPCAT_TEST_LANG=en`. Die Läufe nutzten dasselbe Release-Testprogramm und getrennte temporäre Verzeichnisse.

Die [Bildschirmtests](../../src/dialogs/screen_tests.rs) zeichnen die echten Dialoge mit egui, den Windows-Ersatzschriften und einem temporären Spielstand. Die Fenstergrößen unten sind **logische Punkte**. Die Matrix rechnet mit einer 48 Punkte hohen Taskleiste und einem Fensterrahmen von insgesamt 16 × 40 Punkten. Im laufenden Programm gelten die Arbeitsfläche des jeweiligen Windows-Monitors und die tatsächlichen Maße von Rahmen und Titelleiste.

| Bildschirm in Pixeln | 100 % | 150 % | 200 % |
|---|---:|---:|---:|
| 800 × 600 | 784 × 512 | 517 × 312 | 384 × 212 |
| 1366 × 768 | 940 × 640 | 894 × 424 | 667 × 296 |
| 1920 × 1080 | 940 × 640 | 940 × 632 | 940 × 452 |

Der Test für die Fensterposition setzt den zweiten Monitor links vom Hauptbildschirm an und beginnt nahe der unteren rechten Ecke. Der Chat ist höchstens 480 × 640 Punkte groß. Alle neun Kombinationen verwenden die Standardskalierung der App.

## Bedienung

| Test im Modul `dialogs::screen_tests` | Prüfschritt |
|---|---|
| `station_and_album_reach_the_last_scene` | In allen neun Größen „Post“ öffnen, in der Station zu T17 scrollen, die erste Szene öffnen und schließen. Zum Album zurückscrollen und dort Schließfach 18 öffnen und schließen. Die Einführung und H12 sind vorbereitet. |
| `chat_diary_and_long_message` | In allen neun Größen mit langem Tiernamen schreiben, senden, eine lange ungetrennte Antwort anzeigen und zwischen Chat und Tagebuch wechseln. Die Textbreite wird gegen die sichtbare Fläche geprüft. |
| `small_timer_scrolls_to_last_action` | Bei 340 × 200 Punkten zur letzten Aktion scrollen und „Wieder einblenden“ im Testkanal prüfen. |
| `compact_hub_switch_and_settings_footer` | Auf kleiner Fläche über die Hauptnavigation in die Einstellungen wechseln. Speichern und Schließen bleiben sichtbar. Die Einrichtung bis zum letzten Schritt durchgehen, ohne Windows-Autostart zu verändern. |
| `character_columns_and_selection_contrast` | Die beiden Spalten bei 720 × 510 Punkten auf Überlappung prüfen, den Kontrast der Auswahl messen und bei 340 × 200 Punkten zwischen Garderobe und Gefährten wechseln. |
| `season_grid_is_reachable_in_both_axes` | Im schmalen Saisonfenster vertikal zur Desktop-Auswahl und horizontal zur rechten Option scrollen. |
| `offline_suggestion_needs_a_send_click` | Bei abgeschalteter KI landet ein lokaler Befehl zunächst im Eingabefeld. Erst „Senden“ übergibt ihn. |

Die Tests steuern die Fenster über Maus-, Mausrad- und Texteingaben. Sie suchen die Beschriftungen in der gezeichneten Ausgabe und prüfen vor dem Klick, ob sie vollständig im sichtbaren Ausschnitt liegen. Die Messung erfasst weder einen physischen Monitorwechsel noch geänderte Windows-Anzeigeeinstellungen. 200 % bei 800 × 600 dient als Belastungstest.

## Sichtkontrolle

Der separate [native Test](../../src/dialogs/native_qa.rs) zeichnet Windows-Fenster mit eframe und OpenGL. Seine PNG-Dateien liegen nach Ausführung unter `target/qa-native`. Er erfasst nur den eigenen Fensterinhalt. Die Sichtprüfung ergänzt die Größenmatrix um die Lesbarkeit der Fortschrittswerte, die Farbauswahl, Lunas Symbol, die Sprachwahl und den Chat ohne KI. Die nativen Aufnahmen verwenden die Skalierung des Testrechners.

Bei 150 % zeigte die erneute Sichtkontrolle folgende Änderungen.

- In `home.png` stehen die Werte einschließlich 0 % über den farbigen Balken.
- In `tree.png` liegen Editor und Gefährtenliste in getrennten Spalten. Lunas Eintrag nutzt in egui die einzelne Katzensilhouette. Der zusätzliche schwarze Farbbaustein der zusammengesetzten Emoji-Folge entfällt.
- In `welcome.png` stehen die Sprachnamen und der Weg zu Kylies Ei. Die Auswahl ist dort und in `seasons.png` mit heller Schrift auf gedeckter Fläche lesbar.
- In `chat.png` stehen „KI aus“ und drei lokale Befehle. In `chat_long.png` bleibt die Antwort innerhalb der Blase.
