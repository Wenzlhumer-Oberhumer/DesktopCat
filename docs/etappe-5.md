# Etappe 5 · Geschichte und Rückblick: Bauplan

Beides spielt auf dem Desktop, nicht in einem Fenster.

## Wo etwas liegt

| Teil | Datei |
| --- | --- |
| Zahlen und Kapitel des Jahres (nur echte Daten) | `src/game/review.rs` |
| Zeichnungen und Animationen des Albums | `src/windows/review_art.rs` |
| Album auf dem Desktop: Ablauf, Pause, Zurück, Speichern | `src/app/review.rs` |
| Musik zum Album | `src/music.rs` |
| Staffel 2: Text und Rätsel | `assets/story/11_licht.json` |
| Staffel 2 zum Lesen | `docs/story-8.0.0/` |
| Szenen im Dorf: Orte, Figuren, Rätsel auf dem Kärtchen | `src/app/village_tale.rs`, `src/app/village.rs` |

## Staffel 2 · „Kylie und das Licht von Drüben“

Zehn Szenen (L01 bis L10), sechs Rätsel, Faden `licht`. Beginnt am Strand, sobald Kapitel 12 der ersten Staffel gelesen ist. Zwei Wege führen hin: Im Dorf steht der Ort mit einem 📖, und in der Post liegt eine Karte „Auf dem Desktop spielen“. Zum Nachlesen dient das Album der Geschichte.

- Kein Zeitdruck: Eine angefangene Szene wartet dort, wo sie aufgehört hat.
- Jedes Rätsel hat eine leichte und eine knifflige Fassung, Hinweise und „Gemeinsam lösen“.
- Vier Entscheidungen werden später wieder aufgegriffen.
- Die Texte der ersten Staffel (`docs/story-7.0.0`) sind unverändert.

## Album

Ohne Daten bleibt ein Kapitel weg, statt Nullen zu zeigen. Reduzierte Bewegung ersetzt Übergänge durch ruhige Bilder. Gespeichert wird als PNG im Bilderordner.
