# Ein Spielstand vom Ei bis zu beiden Bonusgeschichten

Der Test [journey_from_fresh_egg_to_both_bonus_endings_in_one_save](../../src/dialogs/story_ui/playthrough_tests.rs) startet mit einer eigenen leeren SQLite-Datei und eigener Konfiguration. Die Spielfunktionen schreiben den gesamten Fortschritt. Der Test bereitet keine Szenenstände, Marken, Antworten oder Belohnungen vor. Die KI und der Ton sind aus, reduzierte Bewegung ist an.

**Ergebnis** – Deutsch und Englisch bestanden einschließlich des anschließenden Spieltags. Jede Sprache verwendet einen durchgehenden Spielstand mit fünf Wiederaufnahmen. Der gezielte Release-Test dauerte auf Deutsch 11,17 Sekunden und mit demselben Testprogramm auf Englisch 11,19 Sekunden. Die Laufzeiten messen automatisierte Eingaben ohne Lesepausen.

Zum Wiederholen im Projektverzeichnis dient `cargo test --release --offline --locked --lib journey_from_fresh_egg_to_both_bonus_endings_in_one_save -- --nocapture`. Die Testsprache lässt sich für den Prozess mit `DESKTOPCAT_TEST_LANG=en` auf Englisch stellen.

## Weg

1. Ei wecken und die Nase als erste Geste wählen. Nach dem Schlüpfen einen Fisch aus der Geldbörse kaufen und füttern. Das kostenlose Handtuch aufstellen.
2. Zimt schließt auf. Luna bekommt das Seil. Bei Roki den Holzlöffel wählen, Milla mit Notizen helfen und in H08 einen dritten Brief schreiben. Nach der ersten Zustellung die Post und die Datenbank neu öffnen. Das Vorlesen ablehnen und den Postweg wählen. Das Wanderfrühstück eröffnen.
3. Das Handtuch wegräumen, wieder aufstellen und die Schwelle im Album untersuchen. Ohne weitere Adoptionen alle drei Szenen jeder der 17 Tierfolgen in der Poststation spielen. Beim nächsten Öffnen die Briefe im Briefkasten prüfen.
4. Die sieben Jahreszeiten in der Saison-Zentrale wählen und die Aufgaben in der Post spielen. Beim nächsten Öffnen im Album an der Tür lauschen, den Bon ansehen, zweimal klopfen und die Wortkarten legen. In H13 die Kurbel drehen und mit dem Stern unterschreiben.
5. In Schließfach 18 die Spur später aufnehmen und den Brief behalten. Unter „Zuhause“ den Lieferkorb öffnen, das Bellen ein- und ausschalten und zweimal am selben Tag drucken. Danach das Album und die aufgestellten Möbel erneut prüfen.
6. Im Laden eine Zimmerpflanze kaufen und zu Hause aufstellen. Bei der Bank ein Sparziel von 60 Spielkeksen für einen Lesesessel eingeben. Die Börse aufrufen und mit Kylie eine Fokuszeit starten.

## Beobachtungen

- Nach einer Zustellung in H08 bleibt genau ein Fach als zugestellt markiert. Der gespeicherte Schritt führt nach dem Öffnen direkt zur zweiten Zustellung.
- Die 17 persönlichen Folgen erzeugen der Reihe nach die Briefe B01 bis B17. Der Briefkasten zeigt nach dem Öffnen alle 17 Absender. Die Anfangsbuchstaben ergeben in den Gruppen des Bons „DU BIST HIER ZU HAUSE“.
- Im Frühling gibt es nach T10.1 eine zusätzliche Entscheidung. Auf „Ja, gern“ bringt Mimi einen Blumentopf für den Bonsai. Der erste Lauf blieb hier hängen, weil der Test nach dem Speichern der Wahl schon die Schlusskarte erwartete. Der Testhelfer bestätigt jetzt zuerst die sichtbare Antwort. Derselbe Fall tritt am Ende von T17 auf.
- Die Tür zum Bonuskapitel wird mit der siebten Saisonmarke zugänglich. Die Tiermarken und Briefe allein reichen nicht. Zwei Klopfer und die fünf Wortkarten öffnen die Geschichte. Danach bleibt Schließfach 18 spielbar.
- Nach der Rückkehr ins Haus bleiben der geöffnete Lieferkorb und das ausgeschaltete Bellen erhalten. Zwei Druckversuche am selben Tag ergeben einen Albumdruck. Handtuch, Posttür, Korb, Fußmatte, Porto und Presse stehen jeweils einmal im Haus. Alle 24 Marken und 17 Briefe bleiben erhalten.
- Erst die Kaufbestätigung im Laden bucht den angezeigten Pflanzenpreis vom Spielkonto ab. Pflanze und Sparziel bleiben nach erneutem Öffnen erhalten. Die Börse zeigt die Altersgrenze. Ein zusätzlicher Kaufversuch mit der jungen Kylie wird trotz verfügbarer Spielwährung abgewiesen. Kontostand und Depot bleiben unverändert.
- Die Fokuszeit endet beim ersten Aufruf des Spieltimers nach Fälligkeit. Die Geldbörse enthält danach mindestens 15 zusätzliche Spielkekse. Ein weiterer Aufruf zahlt nichts mehr aus.
- Auch die vier bisherigen Eingabetests `post_input_all_episodes_first_choices`, `post_input_all_episodes_second_choices`, `puzzle_input_animals_hard` und `puzzle_input_seasons` bestanden nach der Änderung der Abschlussbestätigung.

## Grenzen

Der Test sendet Maus- und Tastaturereignisse an die egui-Ansichten der Post, der Saison-Zentrale und von „Kylies Welt“. Die Post bekommt eine hohe Zeichenfläche, damit die Beschriftungen unabhängig vom Scrollen erreichbar sind. Der Test verwendet für die leichten Fragen die hinterlegten richtigen Antworten. Er prüft ihren Eingabeweg und die Zustandsübergänge. Für die Saisonaufgaben verwendet er vorgegebene Spielzüge.

Fischkauf, Füttern, Möbellieferungen und das Umstellen des Handtuchs laufen direkt über die entsprechenden Spielfunktionen. Für die Fokuszeit erhält der Spieltimer den Fälligkeitszeitpunkt als Testwert. Die Systemuhr bleibt unverändert. Die Wiederaufnahme erneuert Ansicht, Konfiguration und Datenbankverbindung im selben Prozess. Native Windows-Fenster, tatsächlicher Neustart der Anwendung, Desktopanimationen, Langzeitverhalten und die Lesbarkeit auf kleinen Bildschirmen sind hier nicht geprüft.
