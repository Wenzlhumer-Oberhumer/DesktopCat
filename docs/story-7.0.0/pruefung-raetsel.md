# Rätsel und Bedienung · 7.0.0

Die [Eingabetests](../../src/dialogs/story_ui/puzzle_tests.rs) laufen mit dem Filter `puzzle_input_` im Post-Reiter von egui. Jeder Test verwendet eine eigene temporäre Datenbank mit deaktivierter KI. Die [Abnahmeliste](ABNAHME.md) hält den Stand des zentralen Laufs fest.

| Gruppe | Test | Geprüfter Weg |
|---|---|---|
| T01-R bis T17-R | `puzzle_input_animals_hard` | Nach überspielter Einführung alle 51 Szenen über die Poststation abschließen. Jede knifflige Lösung und alle 17 Marken prüfen. Darunter sind wiederholte Töne als Wortkarten, ein Weg mit Fehlversuch, Schalter, Felder mit Vorzeichen und das Lösungswort. |
| P01–P03 | `puzzle_input_story_and_bonus_hard` | Karten zurücklegen, verschieben und nach Fehlversuch korrigieren. Den dritten Brief als mögliche Lösung wählen. Die Fensterläden mit Rückgängig, Neustart und der Folge B, A bedienen. |
| S1–S7 | `puzzle_input_seasons` | Alle sieben Themen über die Saison-Einstellung aktivieren. Die Post erkennt das jeweilige Thema, öffnet die Kalendergeschichte und vergibt nach der Interaktion die Marke. Der Test setzt keine Marken oder Saisonbesuche direkt. |
| M01, M03, SF18-SCHLOSS | `puzzle_input_story_and_bonus_hard` | Acht Zuordnungen eingeben. Am Fensterfeld Rückgängig, Neustart und die Liste der hellen Fenster nach jedem Zwischenzug prüfen. Die fünf Fenster in umgekehrter Reihenfolge drücken. Die Kombination 325 in die drei Schlossfelder eingeben. |
| M02 | `puzzle_input_m02_two_weighings_restart_and_retry` | Drei gegen drei wiegen, Datenbank erneut öffnen, die zweite Wägung aus der ersten ableiten und das Päckchen auswählen. Eine dritte Wägung bleibt gesperrt. Speicherfehler beim Start, beim Wiegen und beim Lösen simulieren. Nach erfolgreicher Wiederholung bleiben die Lösung und der Übungsweg verfügbar. |
| Leicht und Üben | `puzzle_input_easy_and_practice` | Bei allen 24 leichten Aufgaben zuerst falsch, dann richtig antworten. Über „Zum Üben noch einmal“ bei allen 17 Tierfolgen den kniffligen Weg lösen. Der erste Lösungsweg bleibt gespeichert. |
| Hilfen | `puzzle_input_hints_and_together` | Bei 28 Aufgaben beide Hinweise in Reihenfolge lesen. Bei M01 nach dem ersten Hinweis neu öffnen. Alle 35 gemeinsamen Lösungen Zeile für Zeile anzeigen und bestätigen. Die sieben Saisonaufgaben bieten „Gemeinsam lösen“ direkt an. |
| F06, H10, H13 | Alle sechs Tests | Bei ausgeschaltetem Ton und reduzierter Bewegung alle 35 Aufgaben über Tab, Eingabe und Texteingaben lösen. Der Test vergleicht den Fokus mit der sichtbaren Beschriftung. H10 enthält alle drei Festvarianten, H13 zwei einzelne Klopfaktionen und die Wortkarten. P03 braucht keinen Doppelklick. |

Die [Logiktests](../../src/story/tests.rs) ergänzen die Bedienung. `p03_any_odd_odd_sequence` prüft beide Reihenfolgen und zusätzliche Schaltungen. `m02_two_weighings_needed` deckt alle acht Paketpositionen ab. `m03_unique_minimum_derived` prüft alle 512 Teilmengen und bestätigt die Mindestzahl fünf.

**Grenzen.** Die Tests starten für Haupt- und Bonusaufgaben am gespeicherten Rätselschritt. Für die Saisonwahl setzen sie das Thema direkt in der Testkonfiguration. Die Navigation außerhalb der Rätsel, Quizantworten, Hinweise und die Gegenprobe am gesperrten Wiegeknopf verwenden auch simulierte Mausklicks. Das große virtuelle egui-Fenster prüft weder das Scrollen in kleinen Windows-Fenstern noch die physische Tastatur, die Audioausgabe oder die eigenständige Saison-Edition.
