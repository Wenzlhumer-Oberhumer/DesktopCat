# Umsetzungsauftrag · DesktopCat 7.0.0 · Kylie und die Post für später

Du bist der zuständige Entwicklungsagent für DesktopCat 7.0.0 im Projekt `F:\Projects\DesktopCat`. **Integriere das vollständige Geschichtenbuch als spielbaren Teil von 7.0.0.** Arbeite bis zur überprüften Integration in die tatsächlichen Spielabläufe. Übernimm die geschriebenen Dialoge, Figurenentwicklungen, Regie, Rätsel, Wahlmöglichkeiten, Konsequenzen und Belohnungen. Eine Sammlung importierter Texte, eine Galerie zum Durchblättern oder eine einzelne Beispielquest erfüllt diesen Auftrag nicht.

## 1. Verbindliche Quellen und Arbeitsweise

Lies zuerst alle elf Manuskripte `00` bis `10` in `docs/story-7.0.0/` vollständig, einschließlich Tabellen, Nachsätzen, Lösungsteilen und Regieanweisungen. Beginne mit `00-lesen.md`, `01-hauptgeschichte.md` und `08-prompts.md`. Lies längere Dateien bei Bedarf abschnittsweise. Diese Datei ist dein Arbeitsauftrag. Die elf Manuskripte sind der Kanon.

Prüfe den aktuellen Entwicklungsstand von 7.0.0. Nutze bestehende Spielsysteme für UI, Zeit, Inventar, Profile, KI und Speicherung. Bewahre laufende Änderungen anderer Agenten. Ändere das Manuskript nicht, um eine fehlende Funktion als erledigt erklären zu können. Löse kleinere Unklarheiten im Sinne der Geschichte und dokumentiere die Entscheidung.

Lege zu Beginn eine prüfbare Abnahmeliste unter `docs/story-7.0.0/ABNAHME.md` an. Führe für jede ID und jede bedeutsame Verzweigung die Quelle, den Auslöser, die sichtbare Spieleraktion, die Zustandsänderung, die Belohnung oder spätere Auswirkung, den Implementierungsort und den Testnachweis auf. Verwende die Zustände offen, umgesetzt, geprüft oder blockiert. Einträge ohne Testnachweis bleiben ungeprüft. Aktualisiere die Liste während der Arbeit und nutze sie nach jeder Kontextübergabe zum Fortsetzen.

## 2. Vollständiger Inhalt

| Quelle | Verbindlicher Umfang |
| --- | --- |
| `00-lesen.md` | Weltregeln, Milla, Herr Zimt, Postbedingungen, Einstieg mit jedem Tier, Rückblenden, Privatsphäre und Spieltempo |
| `01-hauptgeschichte.md` | H01–H12 mit allen Szenen und Entscheidungen. Alle drei ersten Gesten, beiden Schlüsselwege, drei Antworten an Luna, beiden Fundvarianten, drei Formen des Beistands, drei Zustellwegen, Vorleseerlaubnis, Besuch oder Postweg, drei spielbaren Festvorbereitungen, drei Schlussbildern, Abspann und Nachszene |
| `02-fensterplatz.md` | T01 Kylie, T02 Luna, T03 Hachi, T04 Balu, T05 Drago |
| `03-nachtschicht.md` | T06 Byte, T07 Spooky, T08 Lotti, T09 Pip |
| `04-marktgasse.md` | T10 Mimi, T11 Kitsune, T12 Pao, T13 Hamsti |
| `05-flussbiegung.md` | T14 Roki, T15 Kero, T16 Flocke, T17 Kakao |
| `06-geheimnisse.md` | S1–S7 mit eigenen Interaktionen und Marken, G01–G20 mit ihren individuellen Fundbedingungen und Folgen, beide versteckten Botschaften, geheimes Kapitel H13 und funktionsfähige Druckerpresse |
| `07-loesungen.md` | P01–P03 und T01–T17 mit insgesamt 20 leichten Quizfragen und 20 kniffligen Aufgaben, jeweils zwei abgestuften Hinweisen, nachvollziehbarer gemeinsamer Auflösung und allen zulässigen Lösungen |
| `08-prompts.md` | Vollständige Szenensteuerung, Rollen, Regie, lokale Prompts, Lokalisierung und alle zehn redaktionellen Abnahmetests |
| `09-kleine-tage.md` | B01–B17 als einzeln zugestellte, dauerhaft lesbare Briefe mit unveränderten Initialen sowie D01–D12 als tatsächlich ausgelöste Alltagsszenen |
| `10-schliessfach-18.md` | Eigenständiger Bonusfall nach H12 mit Auftakt, M01–M03, Zahlenschloss, beiden Ausgängen und dem interaktiven Spielzeughund Porto |

Verwende getrennte Bezeichner für die Promptvorlagen D1–D7 aus Datei 08 und die Alltagsszenen D01–D12 aus Datei 09. G01–G20 stehen in Tabellenzeilen. H13 befindet sich in Datei 06. Ein Import nur anhand der Kapitelüberschriften übersieht diese Inhalte.

## 3. So muss sich die Geschichte spielen

- **Kylie bleibt Kylie.** Verwende die originale Calico-Katze `cat_mochi` aus 6.8.0 für Desktop, Rückblenden, Menüs, Porträts, Briefmarken und Zwischensequenzen. Die Babyversion ist kleiner. Fellzeichnung, Gesicht, Augen, Proportionen und Konturen bleiben erhalten. Kein festes Halsband und keine orange Platzhalterkatze. Prüfe die vorhandenen Bildreferenzen.
- **Jede Figur bekommt ihre ganze Geschichte.** Alle 17 Folgen haben jeweils drei spielbare Szenen, also 51 persönliche Szenen. Erhalte Vergangenheit, Konflikt, individuelle Stimme, Entscheidung, Auflösung, Erinnerungsmarke, Brief und sichtbaren Nachklang. Jede Figur behält ihren eigenen Fortschritt. Wer sie noch nicht adoptiert hat, erreicht sie über die Poststation, eine öffentliche Begegnung oder einen Anruf.
- **Zeige die Handlung im Spiel.** Lass den Spieler Kylies Kissen verschieben, die Posttür entdecken, Gegenstände untersuchen, Karten zusammensetzen, Briefbedingungen lösen und das Frühstück vorbereiten. Nutze Animationen, Geräusche und sichtbare Reaktionen. Hinterlege für jede entscheidende Aktion eine erreichbare Alternative mit Tastatur, ohne Ton und mit reduzierter Bewegung.
- **Entscheidungen wirken nach.** Zeige in späteren Szenen die richtigen Gegenstände, Gesten, Dialoge und Orte. „Später“ verschiebt die Szene. Eine Absage löst keinen Besuch aus. Ein privater Brief wird erst nach Zustimmung vorgelesen. In H08 sind beide möglichen ersten Absender und der kreative Weg über einen dritten Brief gültig. Prüfe beim Schlussbild auch die Wahl aus H01 und H05.
- **Rätsel sind echte Interaktionen.** Nutze je nach Aufgabe Karten, Wege, Symbole, Reihenfolgen, Schalter, Codeeingabe oder Waage. Leicht und knifflig bleiben gleichwertig und jederzeit wechselbar. Keine Strafen für Fehlversuche oder Hilfen. Prüfe den erreichten Zustand, wo mehrere Zugfolgen richtig sind. Bei M02 darf die Position des schweren Pakets während eines Versuchs nie wechseln. M03 braucht Rückgängig und Neustart.
- **Geheimnisse bleiben geheim.** Zeige vor dem Finden nur erlaubte Spuren. Ermögliche G11–G13 durch Wiederholen der Schlussbilder. H13 verlangt H12, die 17 persönlichen Marken, sieben Saisonmarken und die beiden gelösten Botschaften. Keine Zusatzpflicht für G01–G20, alle Adoptionen oder Schließfach 18. Beide Bonusgeschichten müssen in beliebiger Reihenfolge spielbar sein. Die sieben Jahreszeiten sind über den Kalender erreichbar, ohne monatelange Wartezeit. Die reine Saison-Edition erhält die sieben eigenständigen Geschichten ohne Tier- oder Wirtschaftssystem.
- **Der Alltag bleibt lebendig.** Spiele D01–D12 nur bei passenden Ereignissen. Die Post zeigt ein dezentes Signal. Offene Dialoge und Rechtsklickmenüs halten die Spielwelt nicht an. In Häusern bleibt das Wetter draußen. Bezahlte Arbeit und Wertpapierhandel bleiben Erwachsenen vorbehalten. Keine Szene verlangt eine Investition oder eine nicht freigegebene Ausgabe.
- **Deutsch und Englisch.** Erhalte den deutschen Originaltext und liefere vollständige englische Spieltexte. Prüfe Wortspiele, Buchstabenrätsel und alle Lösungseingaben in beiden Sprachen. B01–B17 behalten ihre ursprüngliche Reihenfolge und die für das Geheimnis nötigen Initialen. Der englische Weg muss ohne Deutschkenntnisse lösbar sein.

## 4. Zuverlässigkeit, Spielstände und lokale KI

Speichere pro Profil die aktuelle Szene, den letzten bestätigten Handlungsschritt, Entscheidungen, Hinweise, Zustellreihenfolge, Briefstatus, Marken, Geheimnisse, Belohnungen und dauerhaften Folgen. Bewahre den bisherigen Spielstand beim Update. Bestehende Tiere erleben den Anfang als Rückblende. Das Überspringen der Einführung darf keine benötigten Gegenstände oder Hinweise verlieren. Sandbox und Geschichte bleiben getrennt.

Verbuche jede Belohnung genau einmal, auch nach Absturz, Neustart und Wiederholung. Eine Wiederholung darf den gewählten Hauptschluss nur nach ausdrücklichem Speichern ändern. Pro Tier zählt höchstens ein aktiver Wachstumstag täglich. Höchstens 24 Stunden werden wirtschaftlich nachberechnet. Abwesenheit löst keine Rätsel, Zusagen oder privaten Brieföffnungen aus.

Die gesamte Geschichte muss ohne Modell, Internet oder persönliche Lernfreigaben funktionieren. Verwende die handgeschriebenen Szenen als verlässliche Grundlage. Die lokale KI darf passende kurze Reaktionen und Dialogvarianten ergänzen. Übergebe nur die aktuelle Rolle, bereits freigegebene Fakten und den sichtbaren Szenenausschnitt. Kein Zugriff auf das vollständige Lösungsbuch, die Bonusauflösung aus Datei 10, spätere Wendungen oder private Gespräche anderer Figuren. Bei Ausfall greift der geschriebene Text. Spielregeln und bestätigte Nutzeraktionen entscheiden über Fortschritt, Zahlungen und Freischaltungen.

## 5. Nachweis vor der Fertigmeldung

1. Erstelle einen automatischen Vollständigkeitstest mit den erwarteten IDs aus dem Manuskript. Prüfe die drei Szenen je Tier, alle Verknüpfungen, Lokalisierungen, benötigten Objekte und erreichbaren Ausgänge. Ein Test muss fehlschlagen, wenn etwa T14, G10, ein persönlicher Brief oder eine Finalevariante fehlt.
2. Spiele einen vollständigen Weg vom Ei bis zum Abspann und weiter bis H13 mit nur einem adoptierten Tier, ausgeschalteter KI und ohne Echtgeld, Börsenpflicht oder Zeitreise. Prüfe separat Einstieg mit anderem Haupttier, erwachsenem Altspielstand und übersprungener Einführung.
3. Teste alle drei Festvarianten, alle Zustellwege, die Ablehnung eines Besuchs, den Neustart zwischen den zwei Zustellungen, die Wiederholung der Schlussbilder sowie beide Reihenfolgen von H13 und Schließfach 18.
4. Teste alle 20 Quizwege, alle 20 schwierigen Aufgaben und die drei Meisterrätsel mit richtigen und falschen Versuchen, Hinweisen, gemeinsamer Lösung und mehrdeutigen Eingabereihenfolgen. Prüfe beide Geheimcodes aus den tatsächlich angezeigten Briefen und Marken. Teste Porto und die Druckerpresse nach erneutem Laden.
5. Prüfe alle zehn Fälle aus Abschnitt F der Datei 08. Führe die Projekttests, den Release-Build beider Windows-Editionen und die verfügbaren Starttests mit isolierten Testspielständen aus. Prüfe zusätzlich die sichtbaren Abläufe im Spiel. Kennzeichne ausschließlich automatisch geprüfte oder nicht ausführbare Tests ehrlich.
6. Vergleiche zuletzt die Abnahmeliste erneut mit allen elf Originaldateien. Behebe gefundene Lücken und wiederhole die betroffenen Tests. Bleibe bei temporären Fehlern und Kontextwechseln am Auftrag. Keine Fertigmeldung allein auf Basis eines erfolgreichen Builds oder der Anzahl geladener Texte.

Liefere zum Abschluss einen kurzen Bericht mit Soll- und Ist-Zahlen, Verweis auf die Abnahmeliste, ausgeführten Tests, konkretem Einstieg ins Spiel und verbleibenden Einschränkungen. Halte den normalen Bericht spoilerfrei. Der Auftrag ist erst vollständig, wenn sämtliche geforderten Inhalte erreichbar, spielbar, speicherbar und überprüft sind.
