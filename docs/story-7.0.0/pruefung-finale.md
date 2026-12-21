# Prüfung von Hauptgeschichte, Nachspiel und Schließfach 18

Die Tests in [finale_tests.rs](../../src/dialogs/story_ui/finale_tests.rs) bedienen die Post mit egui-Mausereignissen an den Positionen gezeichneter Beschriftungen sowie mit Enter, Esc und Texteingabe. Beim Wiederöffnen erzeugt der Test die Ansicht und die Datenbankverbindung neu. Windows-Fenster, Prozessneustart, Ton, Bildschirmleser und die optische Qualität der Bilder bleiben separat zu prüfen.

## Hauptgeschichte

Die [Abnahmeliste](ABNAHME.md) und die [Übergabe](../uebergabe-7-0-0.md) enthalten die Ergebnisse der deutschen und englischen Läufe.

| ID | Abdeckung in `post_input_f01_egg_to_all_three_breakfasts` |
|---|---|
| F01 | Drei frische Spielstände mit Ei, ausgeschalteter KI und je einem Tier. Alle zwölf Kapitel in Reihenfolge, jede Wahl und jeder Szenenabschluss mit Speicherprüfung. Drei kombinierte Wege, keine vollständige Kreuzung aller Entscheidungen. |
| H01 | Pfote, Nase und Platz führen zu Knopf, Fingerabdruck oder freiem Platz in H12. |
| H02 | Handtuch aufstellen und mit der Post fortfahren. |
| H03 | Schlüsselband oder Zimts Hilfe. Abgleich mit dem Öffnen der Tür in H06. |
| H04 | Je drei Karten und P01 leicht. Die drei Durchgänge erreichen zusammen alle sieben Karten. |
| H05 | Fenster und Becher. Platz, Seil und Buch werden als Untertasse, Schleife und Buch in H12 sichtbar. |
| H06 | Foto oder Holzlöffel im Inventar und im nächsten Kapitel. |
| H07 | Bleiben, Aufschreiben und Selbst erzählen führen in H08 zu Arm, Notizen oder Alleingang. |
| H08, H09 | Milla zuerst, Luna zuerst oder neuer Brief. Vorlesen erlauben oder ablehnen, Besuch oder Post. |
| H10 | A, B und C mit den jeweiligen drei Vorbereitungskarten. Die erneute Auswahl in H12 bestätigt hier dieselbe Variante. |
| H11 | P03 knifflig mit A und B. Die Hilfewege werden separat geprüft. |
| H12-A, H12-B, H12-C | Frühstück eröffnen, frühere Gesten und Tischdetails lesen. Nach Wiederaufnahme liegt von Tisch, Korb und Fensterbank jeweils genau die passende Belohnung vor. |
| H12-NACH | Freier Platz auf dem Bon, Kylies Zusage unter dem Kissen. Bon, Schlussfoto, Briefpapier und Posttür im Spielstand. |

Die Schlusskarte zeigt Kylie und Luna mit dem gewählten Möbel. Kylie erinnert an die erste Geste. Im Album lassen sich die beiden Originaltexte aus H12 aufklappen. Ein eigenes Fotomotiv lässt sich mit `foto_fest` unabhängig vom Fest speichern. Der Brief an das zukünftige Tier bleibt im lokalen Spielstand und wird erst nach Klick auf „Brief speichern“ übernommen. Zum Entfernen den Text leeren und erneut speichern.

`post_input_after_breakfast_notes_photo_and_local_letter` bereitet H12 und die Andenken vor. Er öffnet beide Texte, wählt ein anderes Foto und schreibt einen Brief. Simulierte Schreibfehler bei Foto und Brief, Wiederholung, Wiederaufnahme, Profiltrennung und Verwerfen werden geprüft.

Für F10 spielt `post_input_f10_all_previews_and_explicit_save` alle drei Rückblenden bis zur Schlusskarte. Vorbereitet sind Fest A, ein Tisch, die Posttür, B06 und das gewählte Albumfoto C. Die Vorschau belässt den Spielstand dabei. Erst nach Klick auf „Als Schlussbild speichern“ und Wiederholung nach simuliertem Schreibfehler wechselt `h10_fest` auf B. Das ursprünglich verdiente Möbel, die Post und das separat gewählte Foto bleiben erhalten. Die Vorgehensweise folgt [G11–G13](06-geheimnisse.md).

## Schließfach 18

| ID | Abdeckung in `post_input_locker_both_openings_and_endings` |
|---|---|
| SF18 | Vor H12 gesperrt. Mit vorbereitetem Abschluss H12 alle sechs Szenen im Album durchspielen. Spur sofort oder später aufnehmen. M01–03 und Schloss über die leichte Antwort. H13 bleibt offen. |
| SF18-Abgeben | `sf18_ende=abgeben` und einmal Porto im Haus. Der besondere Papierhinweis fehlt. |
| SF18-Behalten | `sf18_ende=behalten` und Papierhinweis bei Porto. Beide Varianten prüfen das An- und Abschalten des Bellens über die Hausfunktionen und die unveränderte Tierzahl. |

## Geheimnisse

`post_input_album_trails_and_paired_stamps` bereitet Kapitelstände und Marken vor. Vor den Freischaltungen weist die Spiellogik jeden Fund ab. Im Album darf erst die letzte Aktion das Fundfenster öffnen. Esc schließt es. Nach Wiederaufnahme meldet das Spiel alle Funde als bekannt.

| ID | Eingabe oder Gegenprobe |
|---|---|
| G01 | An die Schale klopfen. |
| G02 | Bescheinigung umdrehen. |
| G03 | Handschuhe vor der Teekanne. Auge vor H07, nach H07 winkt Milla beim erneuten Aufklappen. |
| G04 | Den Saal zweimal verlassen und zur Tür zurückkehren. |
| G06 | Erst Hachi, dann Mimi. Teppich bleibt erhalten. |
| G07 | Stumme Klaviertaste D. |
| G08 | Messingbolzen vor der Rosine. Schachtel bleibt erhalten. |
| G09 | Lunas Umschlag über Millas Umschlag legen. |
| G10 | Unter die Stange schauen. Die Zeichnung der 17 Sternbilder und der Messingtasse braucht noch eine Sichtprüfung. |
| G15 | Hachi als Gegenprobe, dann Kero und Pao. |
| G16 | Spooky als Gegenprobe, dann Hachi und Lotti. |
| G17 | Schublade öffnen und Einlegeboden anheben. |
| G18 | Byte allein genügt nicht. Spooky und Byte zusammen führen zum Fund. |
| G19 | Brief umdrehen und Adresse berühren. Signiertes Schild bleibt erhalten. |

G14 hat einen eigenen Test `post_input_g14_night_and_free_fountain`. Mit ersetztem Nachtwert prüft er die Sperre vor T11.3 sowie die Sichtbarkeit bei Tag und Nacht. Ein Besuch mit leerer und einer mit gefüllter Geldbörse lassen Bargeld und Bankguthaben unverändert. Die Systemuhr wird dabei nicht umgestellt.

Für G05, G11–13 und G20 gibt es ergänzend `post_input_g11_retry_and_album_discovery` und `post_input_g20_needs_real_storage_and_replacement` in [story_ui.rs](../../src/dialogs/story_ui.rs).
