# Desktop Cat 9.0.0 · Lokale Abnahme

## Windows

- 419 Bibliothekstests und drei weitere Tests bestanden mit `cargo test --locked --offline` im isolierten Profil. 13 optionale Tests sind in dieser Zahl ausgenommen.
- Die Tests decken unter anderem die drei Ausgänge der Fähre, Wiederholungen, Rätsel, Profiltrennung und den Brief nach 14 Spieltagen ab. Kylies Bildvergleiche und 18 unterscheidbare Gesichtsausdrücke bestanden. Die Tests für den Zimmereditor, Sparen, Lohn, Nebenjobs und die Rotation der lokalen Sicherungen bestanden.
- Separat bestand `windows_dialog_screens`. Die Software-Renderings der Fähre bei 384 × 480 und 850 × 740 wurden angesehen. Nach der Anpassung sind bei 384 × 480 beide ersten Antworten sichtbar. Arbeit wurde mit Ei und ausgewachsenem Tier geprüft, das Zimmer mit Ei. Diese Aufnahmen ersetzen keine Prüfung an echten Monitoren mit verschiedenen DPI.
- Der zusätzliche CPU-Test mit Qwen3 0.6B, LFM2.5 1.2B, Qwen3 1.7B und Gemma 3 1B bestand. Bei den kurzen deutschen Aufgaben gab es inhaltlich unpassende Antworten. Die Modelle dürfen keine Rätsel bewerten.

## Weitere Abnahme

- XInput ist über simulierte Tastenfolgen getestet. Reale Controller, Trennen und Wiederverbinden sowie die Bedienung auf dem Sofa bleiben zu prüfen.
- Das Zimmeralbum und die lokalen Abzeichen sind Teil der Desktop-App. Es gibt keine Steam-Anbindung. Web und Android besitzen einen eigenen Funktionsumfang.
- Mit einem langen Spielstand jede Zimmeränderung und die Wiederherstellung aus einer Tagessicherung manuell prüfen. Die Varianten mit einem echten laufenden Spiel und einem frischen Windows ohne Entwicklungswerkzeuge stehen noch aus.
