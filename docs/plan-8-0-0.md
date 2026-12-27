# Desktop Cat 8.0.0 · Plan

Auftrag vom 22.12.2026. Ein großes Update, danach wieder häufig kleine. Ziel ist später Steam. Bis dahin läuft das Spiel privat, auch auf einem schwachen Laptop.

## Leitlinien

- **Gemütlich und entspannt.** Der schönste Moment ist, der Katze zuzusehen. Keine Strafen für Abwesenheit, kein Zeitdruck.
- **Kylie bleibt optisch exakt das Original aus 6.8.0.** `tests/kylie.rs` ist die Grenze. Neue Posen bekommen eigene Zustände, bestehende bleiben pixelgleich.
- **Kein Server, kein Konto, kein Steam.** Alles funktioniert offline und ohne KI. Mit KI wird es persönlicher.
- **KI wird wichtiger.** Regeln entscheiden, wann etwas passiert, das Modell formuliert. So klappt es auch mit den leichten Modellen.
- **Zustimmung pro Quelle.** Kalender, Programme und Bildschirm sind einzeln abschaltbar. Aktionen am PC nur nach Bestätigung.
- **Rücksicht.** Keine Streiche und kein Ansprechen bei Vollbild, Spielen, Besprechungen, gedrückter Maustaste oder in Ruhezeiten.

## Etappe 1 · Kylie lebt auf dem Desktop

- [x] Auf echten Fenstern sitzen und laufen, mitfahren, wenn das Fenster bewegt wird, sanft herunterfallen, wenn es schließt.
- [x] Auf der Taskleiste schlafen. Ein Spielzeug-Icon herumschieben (nie echte Desktop-Symbole).
- [x] Verstecken spielen hinter Fenstern. XXL-Tag. Tricks beibringen: Sitz, High-Five, Apportieren.
- [x] Streiche: kurz den Mauszeiger klauen, Pfotenabdrücke, Sprechblase verdrehen. Abschaltbar, Escape beendet sofort.
- [x] Rache: Wer frech zu Kylie ist (schütteln, werfen, beleidigen), bekommt später einen harmlosen Streich. Entschuldigen und Streicheln versöhnt.

## Etappe 2 · Kylie denkt mit

- [x] Proaktiver Agent mit Auslösern, Ruhezeiten, Häufigkeitsgrenze und Verlauf „Warum hast du mich angesprochen?“.
- [x] Kalender: eigene Termine, `.ics`-Datei und privater `.ics`-Link (nur lesen). Erinnern, Tagesüberblick am Morgen, Lücken für Pausen erkennen.
- [x] Aufgabenliste, Geburtstage, Zeitkapsel (heute schreiben, später öffnen).
- [x] Fokus-Begleiter: 25 Minuten nebeneinander arbeiten, danach zusammen feiern. Eigene Zeiten, Wochenübersicht.
- [x] Wohlbefinden: Trinken, Pausen, Dehnen mit Kylie. Lernmodus mit eigenen Vokabelkarten.

Stand 22.12.2026, Etappe 1 und 2: alle Tests auf Deutsch und Englisch, Kylie-Bildtest, Übernahme eines Spielstands aus 7.3.0. Springen, Mitfahren, Herunterfallen und Verstecken sind mit echten Fenstern geprüft (`she_lives_on_a_real_window`, `she_really_hides_behind_a_window`, beide mit `--ignored`). Offen vor der Veröffentlichung: Mauszeiger-Streich von Hand ausprobieren, einen echten Kalender-Link verbinden, eigene KI-Gedanken mit einem leichten Modell ansehen, Gegenprüfung durch einen zweiten Agenten.

## Etappe 3 · Besuch, Freundschaft, eigene Tiere

- [x] Katzen-Besuch per Code ohne Server: Kylie reist mit Geschenk zur Freundin und kommt mit Postkarte zurück. Codes werden geprüft, wirken nur einmal und enthalten keine Gespräche oder Erinnerungen. Kommt kein Rückkehr-Code, kehrt sie nach einigen Tagen von selbst heim.
- [x] Tier-Editor: Farben, Muster, Accessoires. Kylie selbst ist nicht veränderbar.
- [x] Persönlichkeit entwickelt sich durch das eigene Verhalten. Freundschaft, Streit und Versöhnung zwischen Tieren.

Stand 22.12.2026, Etappe 3: Build ohne Warnungen, alle Tests auf Deutsch und Englisch, Kylie-Bildtest, Start mit frischem Spielstand und mit einem aus 7.3.0. Koffer, Gast und Streit sind mit echten Fenstern geprüft (`suitcase_guest_and_quarrel_reach_the_desktop`, `--ignored`). Dabei gefunden und behoben: Ein sofort nach dem Schließen geöffnetes Fenster konnte unsichtbar bleiben. Offen: Gegenprüfung durch einen zweiten Agenten.

## Etappe 4 · Eine kleine Welt

- [x] Dorf mit Post, Markt, Strand und Bahnhof. Mehrere Zimmer, Etage und Balkon.
- [x] Garten, Angeln, Kochen mit Rezeptbuch, Café mit Stammgästen.
- [x] Reisen mit Souvenirs. Jahrmarkt mit Minispielen. Bandprobe. Feste im Jahreslauf.
- [x] Tag und Nacht am Fenster, Träume als Miniszenen, Musik passend zu Stimmung und Jahreszeit.
- [x] Eigene Zeichnungen für alle Möbel, die noch geliehene Bilder nutzen.

## Etappe 5 · Geschichte und Rückblick

- [x] **Jahresrückblick „Unser Jahr mit Kylie“.** Schwerpunkt dieses Updates: animiertes Album mit Kapiteln, Übergängen, Zahlen, Fotos, Musik und persönlichem Schluss. Mit Pause, Zurück, reduzierter Bewegung und Export als Bilder. Zeigt nur echte Daten, auch bei wenig Daten schön.
- [x] Staffel 2 der Geschichte mit neuem Geheimnis, DE und EN, ohne KI vollständig spielbar.

Stand 23.12.2026, Etappe 4 und 5: Dorf, Album und Staffel 2 spielen auf dem Desktop, nicht in einem Fenster. Build ohne Warnungen, 365 Tests auf Deutsch und 365 auf Englisch, Kylie-Bildtest, Start mit frischem Spielstand und mit einem aus 7.3.0. Die sechs Tests mit echten Fenstern laufen durch. Am echten Desktop gesehen: Strand mit Angebot der ersten Szene, Album auf Englisch, mit frischem und mit übernommenem Spielstand, Deckblatt bei reduzierter Bewegung (dort blättert man selbst mit „Blättern ›“), Musiksignal des Albums. CPU-Last auf diesem PC: Strand 8,4 %, Album 6,6 % eines Kerns. Offen am echten Desktop: Staffel 2 von Hand durchklicken, Album per Klick speichern, blättern und „Noch einmal“, Fotoseite bis zum Ende, die übrigen Orte des Dorfs, das Dorf auf Englisch. Außerdem offen: Messung auf einem schwachen Laptop, Gegenprüfung durch einen zweiten Agenten.

## Etappe 6 · Technik

- [x] Mods als reine Daten: Möbel, Tiere, Geschichten. Kein ausführbarer Code.
- [x] Spielstand exportieren und auf einem anderen PC importieren.
- [x] Sparmodus für schwache Laptops, Ruhemodus bei Spielen, gemessene CPU-Last.
- [x] Größere Schrift, Farbenblind-Modus, vollständige Tastaturbedienung.

Stand 27.12.2026, Etappe 6: erscheint als 8.3.0. Aufbau, Messwerte und offene Handprüfungen in [etappe-6.md](etappe-6.md).

## Bewusst nicht in 8.0.0

Handy-App und gemeinsame Live-Quests brauchen Server, Steam-Funktionen kommen später.

## Abnahme je Etappe

Build ohne Warnungen, alle Tests, Kylie-Bildtest, Gegenprüfung durch einen zweiten Agenten, Start mit frischem und mit übernommenem Spielstand. Am 23.12.2026 hat der Nutzer entschieden, 8.0.0 mit den Etappen 1 bis 5 zu veröffentlichen. Etappe 6 folgt als eigenes Update.
