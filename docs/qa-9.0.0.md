# Desktop Cat 9.0.0 · Lokale Abnahme

## Windows

- 419 Bibliothekstests und drei weitere Tests bestanden mit `cargo test --locked --offline` im isolierten Profil. 13 optionale Tests sind in dieser Zahl ausgenommen.
- Die Tests decken unter anderem die drei Ausgänge der Fähre, Wiederholungen, Rätsel, Profiltrennung und den Brief nach 14 Spieltagen ab. Kylies Bildvergleiche und 18 unterscheidbare Gesichtsausdrücke bestanden. Die Tests für den Zimmereditor, Sparen, Lohn, Nebenjobs und die Rotation der lokalen Sicherungen bestanden.
- Separat bestand `windows_dialog_screens`. Die Software-Renderings der Fähre bei 384 × 480 und 850 × 740 wurden angesehen. Nach der Anpassung sind bei 384 × 480 beide ersten Antworten sichtbar. Arbeit wurde mit Ei und ausgewachsenem Tier geprüft, das Zimmer mit Ei. Diese Aufnahmen ersetzen keine Prüfung an echten Monitoren mit verschiedenen DPI.
- Der zusätzliche CPU-Test mit Qwen3 0.6B, LFM2.5 1.2B, Qwen3 1.7B und Gemma 3 1B bestand. Bei den kurzen deutschen Aufgaben gab es inhaltlich unpassende Antworten. Die Modelle dürfen keine Rätsel bewerten.

## Zusätzliche Tests

Alle 13 optionalen Tests liefen einzeln oder in Gruppen erfolgreich. Dafür waren unterschiedliche Testumgebungen nötig.

- Der echte Dialog öffnete sich in der Windows-Sitzung zunächst nicht. Die Diagnose ergab fehlendes OpenGL 2.0. Zwei Wiederholungen mit der bereits vorhandenen Qt-Softwarebibliothek im isolierten Testordner bestanden, zuletzt am unveränderten Tag. Das Setup liefert diese Bibliothek nicht mit. Die anderen fünf Fenstertests bestanden direkt, darunter das laufende Spiel bei offenem Kontextmenü.
- Gemma 4 E4B lief lokal mit 20 angeforderten GPU-Schichten. Story und gestreamter Chat bestanden. Die Codegenerierung legte ein Python-Projekt an. Nur fest vorgegebene Python-Beispiele wurden ausgeführt. Lokale React-API und gespeicherte Projekte bei 360 × 320 auf Deutsch und Englisch bestanden. Für diese Tests war das Miniconda-Verzeichnis mit den DLLs im Prozesspfad.
- Ein Slot aus dem Speichertest wurde in ein leeres Profil eingelesen. Dafür wurden keine persönlichen Nutzerdaten verwendet.
- Lokales Windows-Setup von 8.5.1 auf 9.0.0 im isolierten QA-Ordner bestanden. Beide Programme starteten, je 23 Dateien stimmten überein. Falscher Installationspfad, belegte Installation und blockierte Deinstallation wurden abgewiesen. Die abschließende Deinstallation war erfolgreich.

## Weitere Abnahme

- XInput ist über simulierte Tastenfolgen getestet. Reale Controller, Trennen und Wiederverbinden sowie die Bedienung auf dem Sofa bleiben zu prüfen.
- Das Zimmeralbum und die lokalen Abzeichen sind Teil der Desktop-App. Es gibt keine Steam-Anbindung. Web und Android besitzen einen eigenen Funktionsumfang.
- Mit einem langen Spielstand jede Zimmeränderung und die Wiederherstellung aus einer Tagessicherung manuell prüfen. Die Varianten mit einem echten laufenden Spiel und einem frischen Windows ohne Entwicklungswerkzeuge stehen noch aus.
