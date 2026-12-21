# Feedback an den Entwicklungsagenten · DesktopCat 7.0.0

Arbeite am bestehenden 7.0.0-Auftrag weiter. Behandle diese Rückmeldung als priorisierte Zwischenabnahme. Prüfe zuerst, was seit dem geprüften Stand bereits zusammengeführt wurde. Erhalte laufende Arbeiten, übernimm keine fremden Arbeitskopien ungeprüft und vermeide Doppelarbeit. Die vollständige Vorgabe aus [11-umsetzungsauftrag.md](story-7.0.0/11-umsetzungsauftrag.md) bleibt bestehen.

## Beobachteter Stand

Geprüft wurde der Arbeitsbaum auf `dev` bei `05872b4` am 19. Dezember 2026 gegen 23:23 Uhr Ortszeit, einschließlich der zu diesem Zeitpunkt uncommitteten Inhalte in 03, 05 und 10. Die folgenden Zahlen sind eine Momentaufnahme. Zwei weitere Arbeitskopien waren vorhanden. Insbesondere wurden parallel Änderungen an Markt und Simulation vorbereitet.

| Bereich | Ergebnis des Zwischenchecks | Aussagekraft |
| --- | --- | --- |
| Original-Kylie | 3 von 3 Bildtests bestanden | Referenzen, kleinere Babyansicht und Rückkehr zum Original nach dem Ablegen von Zubehör |
| Spielsysteme | 14 von 14 Tests unter `game::` bestanden | Bestehende Regeln wurden geprüft. Abweichungen von den Produktentscheidungen unten bleiben bestehen. |
| Geschichte | 9 von 26 Tests bestanden, 17 fehlgeschlagen | Unter anderem fehlen Hauptgeschichte, einige Episoden, Geheimnisse, Briefe und Bedienoberfläche. Mehrere Tests scheitern an denselben fehlenden Daten. |
| Tierfolgen | 24 von 51 persönlichen Szenen gefunden | T06–T09 und T14–T17 liegen als Szenendaten vor. Erreichbarkeit und Spielbarkeit in der Oberfläche sind noch zu belegen. |
| Schließfach 18 | Sechs Szeneneinträge und M01–M03 plus Schloss vorhanden | Der Inhaltstest besteht. Der Einstieg setzt ein abgeschlossenes H12 voraus. |
| Abnahmeliste | 187 Tabellenzeilen mit „offen“ | Kein Prozentsatz für das Gesamtprojekt. Die Liste enthält einzelne Schritte und überlappende Prüffälle. |

Die Zwischenprüfung verwendete die vorhandenen Release-Testprogramme `desktop_cat-bbfc535effadb0ba.exe` und `kylie-970986c2c43bc087.exe` aus dem Abhängigkeitsordner. Die Story-Tests lesen die JSON-Dateien vom Datenträger. Die Spielversion bettet sie beim Kompilieren ein. Deshalb nach jedem vollständigen Inhaltsstand neu bauen. Es gab in dieser Prüfung keinen frischen Release-Build und keinen visuellen Spieldurchlauf.

## Priorität 1 · Zuerst eine sichtbare und speicherbare Spielsequenz

1. **Die Post im Spiel erreichbar machen.** Im geprüften Stand bestand `src/dialogs/story_ui.rs` nur aus zwei Kommentarzeilen. Die Moduldeklaration allein öffnet keine Szene. Verbinde Einführung, Postsymbol, Szenenansicht, Rätsel, Album und Wiederaufnahme mit dem tatsächlichen Desktop. Die vorhandene kurze Einführung unter Ziele darf keine zweite, konkurrierende Geschichte starten.
2. **H01 → H02 → T06.1 als ersten überprüfbaren Weg abliefern.** Ei anklicken, Geste wählen, Original-Kylie schlüpfen lassen, Kissen verschieben, Posttür entdecken, kostenlose Decke platzieren, Brief lesen, neu starten und Byte über die Post kennenlernen. Das muss mit ausgeschalteter KI und ohne zweite Adoption funktionieren. Prüfe denselben Einstieg mit einem bereits erwachsenen Tier, ohne seinen Entwicklungsstand zurückzusetzen.
3. **Alle Inhalte ergänzen und verbinden.** Beim Check enthielten `01_main.json`, `02_fensterplatz.json`, `04_marktgasse.json`, `06_geheimnisse.json`, `08_roles.json` und `09_kleine_tage.json` jeweils nur ein leeres Objekt. Prüfe zuerst den aktuellen Stand. Ergänze noch fehlende Inhalte samt deutscher und englischer Fassung. T06.1 bis T09.1 warten auf H02. SF18.0 wartet auf H12. Auch ein übersprungener Einstieg muss den Zugang ermöglichen.
4. **Prüfbare Interaktionen statt reiner Textwechsel.** Beim ersten Kissen soll Kylie sichtbar Platz machen. In H04 setzt der Spieler die Einladung zusammen. In H08 werden die zwei Fächer nach einer echten Zustellung aktualisiert. In H11 ändern die gedrückten Taster die Blenden. H12 greift Geste, Tischdetail und Festwahl sichtbar auf. Porto und die Druckerpresse müssen als benutzbare Objekte im Haus ankommen.

## Priorität 2 · Verlust von Briefen und Belohnungen verhindern

- **Konkreter Fehlerpfad in `src/story/mod.rs` bei `open_post`.** Ein ausstehender Brief wird auch dann aus der Warteschlange gelöscht, wenn kein passender Brieftext geladen wurde. Spiele T06.3 bei fehlendem B06 durch, öffne die Post, stelle B06 wieder bereit und öffne erneut. B06 muss genau einmal erscheinen. Ungültige Inhalte müssen einen verständlichen Hinweis liefern und den Eintrag erhalten.
- **Zusammengehörige Änderungen in einer SQLite-Transaktion speichern.** `reward` beansprucht zuerst die Belohnung und speichert das Objekt danach getrennt. Auch `find_secret`, `confirm` und `open_post` schreiben mehrere voneinander abhängige Werte. Ein Abbruch im falschen Moment kann den Anspruch verbrauchen, obwohl die Belohnung fehlt. Schreibe Fortschritt, Anspruch, Gegenstand und gegebenenfalls Briefstatus gemeinsam. Zeige Erfolg erst nach erfolgreichem Abschluss. Behandle Speicherfehler ausdrücklich.
- **Absturztest ergänzen.** Erzwinge im isolierten Test einen Fehler zwischen Anspruch und Gegenstand sowie zwischen Briefzustellung und Entfernen der Vormerkung. Nach erneutem Öffnen darf es genau einen vollständigen Vorgang geben. Prüfe auch einen schnellen Doppelklick und einen veralteten Dialog nach einem Profilwechsel.
- **Rückblenden isolieren.** Gespeicherte Wahl, reguläres Ende und Inventar müssen beim Ansehen alternativer Schlussbilder erhalten bleiben. Erlaube G11–G13 in der Wiederholung. Verhindere wiederholte Zahlungen und zusätzliche Wachstumstage.

## Priorität 3 · Spielregeln an die getroffenen Entscheidungen angleichen

| Feststellung im geprüften Stand | Änderung und Nachweis |
| --- | --- |
| In `src/game/sim.rs` erhöht bereits ein neuer Tag mit laufender App den Entwicklungsstand. | Trenne Kalenderwechsel und Wachstum. Ein erreichtes Ziel oder abgeschlossenes Abenteuer gewährt pro beteiligtem Tier höchstens einen aktiven Tag. Teste bloßen Start, zwei Erfolge am selben Tag, Zurückstellen der Uhr und eine Woche Abwesenheit. |
| Die Vorratswahl berücksichtigt Vorlieben. Bei leerem Lager kauft `absence_meal` immer `food:kibble`. Ein vorhandenes Futter wird ohne Eintrag im zurückgegebenen Bericht verbraucht. | Wähle eine freigeschaltete, geeignete Lieblingsspeise im Budget, dann eine günstige Alternative, begrenzte Bankreserve, zuletzt Notration. Zeige im Rückblick pro Tier verzehrte Portionen, Kaufpreis und Zahlungsquelle. Teste 24 Stunden, sieben Tage und einen Neustart ohne doppelte Abbuchung. |
| `src/game/shop.rs` prüft bei der Verfügbarkeit die Saison. `src/dialogs/life_shop.rs` bietet die Bank und alle aktiven Geldbörsen als Zahlungsquellen an. | Prüfe Freischaltung nach Alter und Entdeckungen sowie zulässige Zahlungsart in der Kaufregel und in der Anzeige. Ein reiner Bargeldkauf darf trotz vollem Konto scheitern. Das Menü zeigt eine passende Möglichkeit zum Abheben. |
| `src/game/career.rs` und `src/game/market.rs` verwenden das persönliche Bargeld unter anderem für Schichtlohn, Betriebserträge und Depottransaktionen. | Die vereinbarte gemeinsame Bank zahlt bzw. empfängt große Beträge, Löhne und Anlagen. Kleine Aufträge bleiben Bargeld. Zeige vor dem Bestätigen, welches Konto sich um welchen Betrag ändert. Passe die Tests an die Produktentscheidung an. Jeder Handel und jeder neue Kredit braucht ein eigenes Ja. |
| Beim Verkauf liest `sell_all` den Bestand vor Beginn der Transaktion. Die Zahl der gelöschten Zeilen wird nicht geprüft. | Prüfe Bestand und Verkauf gemeinsam in der Transaktion. Zwei gleichzeitige Verkaufsversuche derselben Position dürfen nur einmal Erlös erzeugen. Das ist ein durch Codeprüfung erkanntes Risiko, kein nachgewiesener Doppelverkauf. |
| Die Marktfreischaltung wird parallel überarbeitet. | Nach dem Zusammenführen prüfen, dass ein übernommenes erwachsenes Tier mit drei Aktien und zwei Coins startet. Weitere Werte über aktive Tage und Entdeckungen freigeben. Ein Sandbox-Wechsel darf reguläre Bestände und Konten nicht verändern. |

## Priorität 4 · Die Geschichte soll sich wie Kylies eigene Welt anfühlen

- **Erstes Erfolgserlebnis.** Lass den ersten Brief wirklich unter dem Kissen hervorkriechen. Bei reduzierter Bewegung reichen zwei klare Zustände. Ein kleiner sichtbarer Abstand von genau einer Pfotenbreite wird am Schluss wieder aufgegriffen.
- **Unterschiedliche Stimmen.** Byte darf eine Pause in Sekunden messen, Pip schweigend ein Stück Schal anbieten und Luna eine Tasse zur Seite schieben. Nutze die im Manuskript vorgesehenen Gesten, Pausen und Gegenstände auch bei deaktiviertem Modell.
- **Entdeckungen ohne Spoiler.** Zeige bei neuen Spuren ein kleines verändertes Objekt und im Album genau einen passenden Hinweis. Verrate vor dem Fund keine Belohnung. Es muss immer einen tastaturbedienbaren Weg geben.
- **Einladungen ohne Druck.** Bei „Heute nicht“ bleibt der Ort gleich. Ein abgelehnter Besuch darf auch nach einer verspäteten KI-Antwort oder dem nächsten Start nicht beginnen. Der Postweg bleibt offen.
- **Das Ergebnis einer Entscheidung zeigen.** Eine Auswahl soll beim nächsten Besuch wiedererkennbar sein. Vergleiche etwa bei Luna den Taktgeber mit dem Blumentopf und bei Pip die Nachrichten mit der neunten Naht. Prüfe pro Tier mindestens eine sichtbare Folge außerhalb der Dialogansicht.

## Abschlussprüfung und nächste Rückmeldung

Im Testhelfer `play` in `src/story/tests.rs` werden Rätsel direkt mit `mark_solved` abgeschlossen. Behalte diesen schnellen Ablaufcheck, ergänze aber einen Durchlauf über echte Antworten und die Bedienelemente. Der Test `prompts_never_carry_spoilers` lief mit leerer Rollendatei grün, weil seine Schleife nichts prüfen musste. Prüfe vorher die 19 erwarteten Rollenkarten und danach echte frühe Szenen mit den tatsächlich verwendeten Kontextdaten. Ein bloßer Textfund im UI-Quelltext ist kein Bediennachweis.

Nach dem Zusammenführen in einer isolierten Testumgebung ausführen:

```powershell
cargo test --release --lib story::tests::
cargo test --release --lib game::
cargo test --release --test kylie
cargo test --release
cargo build --release --bins
```

Prüfe beide Windows-Versionen mit frischen Testprofilen. Dokumentiere den sichtbaren Weg vom Ei bis zur Post, eine schwierige Rätselinteraktion, die Wiederaufnahme nach Neustart und einen Rückkehrbericht. Verwende dafür eigene Testdaten. Die Zielversion 7.0.0 erst im abgestimmten Release-Schritt in Paket, Installer und Anzeige konsistent setzen. Keine Veröffentlichung aus diesem Prüfauftrag heraus.

**Nächste Rückmeldung an den Auftraggeber** — Nenne Commit, tatsächlich spielbare Wege, Testergebnisse und verbleibende Blocker. Aktualisiere [ABNAHME.md](story-7.0.0/ABNAHME.md) mit Nachweisen. Trenne importiert, im Spiel erreichbar, automatisch geprüft und im laufenden Spiel angesehen. Der erste Zwischenmeilenstein ist eine spielbare Postsequenz mit funktionierendem Neustart. Danach den vollständigen Auftrag fortsetzen.
