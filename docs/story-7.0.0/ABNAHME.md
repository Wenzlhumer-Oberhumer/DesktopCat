# Abnahmeliste · Kylie und die Post für später (7.0.0)

Zustände sind **offen**, **umgesetzt**, **geprüft** (nur mit Testnachweis) und **blockiert**. Eine automatische Prüfung belegt ausschließlich den angegebenen Umfang. Sie ersetzt keinen sichtbaren Durchlauf in der App.

Zwischenstand vom 20.12.2026 · [Testergebnisse und Übergabe](../uebergabe-7-0-0.md) · [Spielwege mit Spoilern](12-spielcheck.md). Der übergreifende Logiktest `full_path_one_pet_no_ai_real_answers_to_credits_h13_and_locker_in_both_orders` deckt alle 17 Tierfolgen und drei Festvarianten ab. `whole_book_renders_without_moving` rendert die Schritte ohne Benutzereingabe.

### Nachweise aus dem Postreiter am 20.12.2026

Die folgenden acht ursprünglichen Eingabetests laufen im Release-Testprogramm. Sie schicken Maus- und Tastaturereignisse an den gerenderten [Postreiter](../../src/dialogs/story_ui.rs). Ein erneutes Öffnen erzeugt eine neue egui-Oberfläche und eine neue Verbindung zum isolierten Spielstand im gleichen Prozess. **Für sämtliche hier beschriebenen Wege bleibt die Sichtprüfung im laufenden Windows-Spiel offen.**

| Kurzverweis | Testname | Geprüfter Ausschnitt |
| --- | --- | --- |
| Posteingang | `post_input_intro_to_byte_with_towel_retry_and_restarts` | Ohne KI von H01 über H02 bis zum Ende von T06.1, einmal ab Ei und einmal mit erwachsener Kylie. Fehler und Wiederholung beim Aufstellen. |
| Zustellung | `post_input_three_deliveries_reopen_and_choose_privacy` | H01–H07 als erledigt vorbereitet. Drei Zustellwege, Zustand beider Fächer nach Wiederaufnahme, „Später“ und Postweg. |
| Funde | `post_input_g11_retry_and_album_discovery` | H03/H12 und Hauptschluss A vorbereitet. G05 im Album, G11–G13 in Wiederholungen, Fehler beim Speichern und erneuter Versuch. |
| Wiederbesuche | `post_input_revisit_gestures_stitches_and_cards` | Gespeicherte Wahlen vorbereitet. Nase, Bytes unterbrechbare Pause, Pips neunte Naht, sieben Kartentitel und unveränderter Fortschritt. |
| Kissen | `post_input_g20_needs_real_storage_and_replacement` | H12 und Handtuch vorbereitet. Einlagern und erneutes Aufstellen über Hausfunktionen, Entdeckung am Albumobjekt per Eingabe. |
| Absage | `post_input_luna_decline_survives_reopen` | Einladung als Ereignis ausgelöst. „Heute nicht“ gewählt, Post neu geöffnet, kein Besuch aktiv. |
| Tierfolgen | [post_input_all_episodes_first_choices und post_input_all_episodes_second_choices](../../src/dialogs/story_ui/episode_tests.rs) | Nach übersprungenem Einstieg je 51 Szenen in der Poststation, einmal alle ersten und einmal alle zweiten Antworten, 17 leichte Quiz, Wegkarte, Marken und einmalige Briefzustellung nach erneutem Öffnen. Keine Prüfung sämtlicher Kombinationen oder anderer Zugänge. |
| Rätsellogik | `every_puzzle_accepts_its_real_answer_and_rejects_a_wrong_one` | Richtige und falsche Eingaben für alle 35 Aufgaben. Die ergänzenden Eingabetests sind unter Rätsel beschrieben. |
| Rückkehr und Datenschutz | [f08_erasing_private_chat_preserves_both_endings_and_static_letters und f09_week_away_preserves_sealed_letters_puzzle_and_invitation](../../src/story/tests.rs) | Jeweils isolierte Testdaten und erneutes Öffnen der Datenbank. Die KI war nicht aktiv. |
| Logikdurchlauf | `full_path_one_pet_no_ai_real_answers_to_credits_h13_and_locker_in_both_orders` | [Story-Logik](../../src/story/tests.rs), echte Rätselantworten, Platzierungsereignis und Saisons simuliert. |
| Möbeltest | `interactive_rewards_keep_their_pose_and_have_distinct_drawings` | [Hauslogik](../../src/windows/house.rs), Belohnungen direkt vergeben. Verglichen werden Renderdaten und gespeicherter Zustand nach Benutzung. |

### Nachweise für die 81 nachgeprüften Punkte

Die 42 zunächst offenen und die 39 zunächst umgesetzten Zeilen sind in der Tabelle einzeln zugeordnet. Die Nachweise beziehen sich auf die jeweilige Prüfebene. Am 21.12.2026 kamen der [zusammenhängende Durchlauf](pruefung-durchlauf.md), die [Bildschirmprüfung](pruefung-bildschirme.md), der [lokale Qwen-Test](pruefung-lokale-ki.md) und die [Installationsprüfung](pruefung-installer.md) hinzu. Die redaktionelle Freigabe der Texte bleibt separat.

| Verweis | Test und Umfang |
| --- | --- |
| Frühstück, Nachspiel, Schließfach | [Hauptgeschichte und beide Enden](pruefung-finale.md) mit drei Spielständen ab Ei, einem vorbereiteten Album sowie separaten Wegen für Schließfach 18. |
| Albumspuren, Nachtfund | [Geheimnisse](pruefung-finale.md#geheimnisse) mit vorbereiteten Freischaltungen. Kontrollierte Tageszeit für G14. |
| Rätsel | [Sechs Eingabetests mit Aufgaben, Hinweisen und Lösungen](pruefung-raetsel.md). Saisonwechsel werden direkt über die Einstellung ausgelöst. |
| Alltag | [Ereignisse, Karten, F02 und F04](pruefung-alltag.md) mit eigenen Datenbanken, kontrollierter Spielzeit und Buchungsvergleich. |
| Tierfolgen | [check_reunions](../../src/dialogs/story_ui/emotion_tests.rs) wird nach beiden Tierdurchläufen aufgerufen. Alle 17 Besuche, die jeweilige Geste und unveränderte Story- und Altersdaten. Bei Byte wird der Ablauf der Pause simuliert. |
| Baby | `f03_baby_keeps_full_caption_and_original_portrait` prüft Tierlaut, längste Tierzeile, Bildunterschrift und die originale Kylie-Textur. Dazu kommen die drei [Referenztests](../../tests/kylie.rs). |
| Englisch | `story_english_pairs_and_ticket_match_the_player_input` prüft die Sprachpaare und T07. Separater Prozess mit `DESKTOPCAT_TEST_LANG=en` für die Post- und Alltagstests. |
| Spoiler und Varianten | `prompts_never_carry_spoilers`, `f07_early_questions_and_model_guesses_do_not_reveal_the_bell_or_mail` und `story_ai_variant_is_optional_and_never_replaces_the_original`. Reale frühe Zeilen, konkrete Testfragen und simulierte lokale Antworten. Kein Nachweis für beliebige Umformulierungen oder ein bestimmtes Modell. |

### Einzelabnahme

| ID | Quelle | Auslöser | Spieleraktion | Zustand | Belohnung/Folge | Ort | Test | Status |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| H01 | 01 | Start als Ei oder erwachsenes Tier | Anklopfen, Hand oder Warten, dann Pfote, Nase oder Platz und Kissen verschieben | h01_geste | Stern und Knopfschale, Baby nach H01 bzw. erwachsene Kylie bleibt erwachsen | 01_main.json, StoryUi::picture | Posteingang, beide Altersstufen mit einer Katze | geprüft (egui, Pfote) |
| H02 | 01 | Nach H01 | Handtuch oder Möbel aufstellen, Umschlag lesen | Neues Ereignis furniture_placed am aktuellen Schritt | Bescheinigung und Foto | Story::confirm, house::place_intro_towel | Posteingang, towel_event_and_g20_only_after_commit | geprüft (egui und Logik, Handtuch) |
| H03 | 01-hauptgeschichte.md | Foto untersucht | Schlüssel leihen ODER Zimt schließt auf | h03_weg | Schlüsselband bzw. Zimt hält Tür in H06 | 01_main.json, StoryUi | Frühstück | geprüft (egui) |
| H04 | 01 | Wartesaal entdeckt | Drei Karten wählen, P01 lösen, Albumblatt öffnen | h04_karte_1 bis _3 | Alle sieben Texte aufklappbar | 01_main.json, StoryUi | Frühstück und Wiederbesuche, sieben Karten | geprüft (egui) |
| H05 | 01-hauptgeschichte.md | Einladung zusammengesetzt | Einladen/Pappbecher; Antwort Platz/Seil/Buch | h05_treffen und h05_antwort | Untertasse/Schleife/Buch in H12, Zugmarke | 01_main.json, StoryUi | Frühstück | geprüft (egui) |
| H06 | 01-hauptgeschichte.md | Zugmarke erhalten | Foto oder Holzlöffel bei Roki | h06_fund | Fäustling-Beweis, Rosinenzettel | 01_main.json, StoryUi | Frühstück | geprüft (egui) |
| H07 | 01-hauptgeschichte.md | Fund vorgezeigt | Bleiben/Aufschreiben/Selbst erzählen | h07_beistand | Variante vor H09 | 01_main.json, StoryUi | Frühstück | geprüft (egui) |
| H08 | 01 | Postfach untersucht | P02 leicht lösen, Milla, Luna oder neuen Brief wählen | h08_weg, gespeicherter Schritt | Nach Wiederaufnahme ist ein blaues Fach zugestellt, nach zweiter Zustellung beide | 01_main.json, StoryUi::pigeonholes | Zustellung, alle drei Wege mit neuer Datenbankverbindung | geprüft (egui, leichte Aufgabe) |
| H09 | 01 | Beide blauen Briefe zugestellt | Vorlesen ablehnen, Besuch verschieben, per Post fortfahren | h09_vorlesen, h09_besuch | Keine Zusage bei „Später“, Briefwechsel | 01_main.json, StoryUi::pick | Zustellung, Gegenprobe mit Zustimmung nur im Logikdurchlauf | geprüft (egui, Postweg) |
| H10 | 01-hauptgeschichte.md | Gespräch beendet | Fest A/B/C wählen + Aufgabe | h10_fest | Treffpunkt/Lieferkorb/Fensterbank | 01_main.json, StoryUi | Frühstück und Rätsel, H10A bis H10C | geprüft (egui) |
| H11 | 01-hauptgeschichte.md | Entwurf gespeichert | P03 leicht/knifflig | solved:P03 | Fest darf beginnen | 01_main.json, StoryUi | Frühstück und Rätsel, P03 | geprüft (egui) |
| H12 | 01 | Fest vorbereitet | Frühstück eröffnen, Schlussbild ansehen | h10_fest | Gewähltes Möbel, Tür, Schlussfoto | 01_main.json, StoryUi | Frühstück und Nachspiel | geprüft (egui) |
| H12-NACH | 01-hauptgeschichte.md | Nach Abspann | Brief K. unter Kissen | done:H12 und brief_zukunft | Dauerhafte Belohnungen | 01_main.json, StoryUi | Frühstück und Nachspiel, Kissenbrief und Bon | geprüft (egui) |
| H13 | 06 | H12, 17 Tiermarken und 7 Saisonmarken | Türcode lösen, Stempel wählen | h13_done | Druckerpresse | 06_geheimnisse.json, StoryUi::album | Logikdurchlauf in beiden Reihenfolgen mit Schließfach 18, UI offen | geprüft (Logik) |
| H12-A | 01, 08 | Langer Tisch | Aufgabe H10A abschließen und Fest eröffnen | h10_fest=A | Frühstückstisch | 01_main.json, house::use_piece | Logikdurchlauf und Möbeltest, getrennte Tests für Auszahlung und Benutzung | geprüft (Logik und Renderdaten) |
| H12-B | 01, 08 | Wanderfrühstück | Aufgabe H10B abschließen und Fest eröffnen | h10_fest=B | Lieferkorb | 01_main.json, house::use_piece | Logikdurchlauf und Möbeltest, getrennte Tests für Auszahlung und Benutzung | geprüft (Logik und Renderdaten) |
| H12-C | 01, 08 | Fensterfrühstück | Aufgabe H10C abschließen und Fest eröffnen | h10_fest=C | Leuchtende Fensterbank | 01_main.json, house::use_piece | Logikdurchlauf und Möbeltest, getrennte Tests für Auszahlung und Benutzung | geprüft (Logik und Renderdaten) |
| H01-Pfote | 01 | H01 | Pfote geben | h01_geste=pfote | Erste Geste gespeichert | 01_main.json, StoryUi | Frühstück, gespeicherte Geste und Rückbezug in H12 | geprüft (egui) |
| H01-Nase | 01 | H01 | Nase an Nase | h01_geste=nase | Kylie begrüßt den Spieler beim Wiederbesuch mit der Nase | 01_main.json, StoryUi | Frühstück, gespeicherte Geste und Rückbezug in H12 | geprüft (egui) |
| H01-Platz | 01 | H01 | Ein Stück Platz lassen | h01_geste=platz | Freier Platz beim Wiedersehen, Abstand am Ende | 01_main.json, StoryUi | Frühstück, gespeicherte Geste und Rückbezug in H12 | geprüft (egui) |
| T01.1 | 02-*.md | Kylie Szene 1 | Über die Poststation kennenlernen | scene:T01.1 = done | - | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T01.2 | 02-*.md | Kylie Szene 2 | Leichtes Quiz beantworten | scene:T01.2 = done | - | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T01.3 | 02-*.md | Kylie Szene 3 | Erste oder zweite Antwort wählen | scene:T01.3 = done, t01_wahl | Marke und vorgemerkter Brief | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T01-Q | 07-loesungen.md | Kylie Leicht | Quizantwort | solved:T01 = easy | gleichwertig | 02_fensterplatz.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T01-R | 07-loesungen.md | Kylie Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T01 | gleichwertig | 02_fensterplatz.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B01 | 09-kleine-tage.md | Nach T01 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T02.1 | 02-*.md | Luna Szene 1 | Über die Poststation kennenlernen | scene:T02.1 = done | - | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T02.2 | 02-*.md | Luna Szene 2 | Leichtes Quiz beantworten | scene:T02.2 = done | - | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T02.3 | 02 | Nach T02.2 | Taktgeber oder Blumentopf wählen | t02_wahl | Passende Reaktion bei Luna und Möbel zu Hause | StoryUi::revisit, house::use_piece | Tierfolgen mit beiden Luna-Besuchen und Möbeltest | geprüft (egui und Renderdaten) |
| T02-Q | 07-loesungen.md | Luna Leicht | Quizantwort | solved:T02 = easy | gleichwertig | 02_fensterplatz.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T02-R | 07-loesungen.md | Luna Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T02 | gleichwertig | 02_fensterplatz.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B02 | 09-kleine-tage.md | Nach T02 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T03.1 | 02-*.md | Hachi Szene 1 | Über die Poststation kennenlernen | scene:T03.1 = done | - | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T03.2 | 02-*.md | Hachi Szene 2 | Leichtes Quiz beantworten | scene:T03.2 = done | - | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T03.3 | 02-*.md | Hachi Szene 3 | Erste oder zweite Antwort wählen | scene:T03.3 = done, t03_wahl | Marke und vorgemerkter Brief | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T03-Q | 07-loesungen.md | Hachi Leicht | Quizantwort | solved:T03 = easy | gleichwertig | 02_fensterplatz.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T03-R | 07-loesungen.md | Hachi Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T03 | gleichwertig | 02_fensterplatz.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B03 | 09-kleine-tage.md | Nach T03 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T04.1 | 02-*.md | Balu Szene 1 | Über die Poststation kennenlernen | scene:T04.1 = done | - | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T04.2 | 02-*.md | Balu Szene 2 | Leichtes Quiz beantworten | scene:T04.2 = done | - | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T04.3 | 02-*.md | Balu Szene 3 | Erste oder zweite Antwort wählen | scene:T04.3 = done, t04_wahl | Marke und vorgemerkter Brief | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T04-Q | 07-loesungen.md | Balu Leicht | Quizantwort | solved:T04 = easy | gleichwertig | 02_fensterplatz.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T04-R | 07-loesungen.md | Balu Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T04 | gleichwertig | 02_fensterplatz.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B04 | 09-kleine-tage.md | Nach T04 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T05.1 | 02-*.md | Drago Szene 1 | Über die Poststation kennenlernen | scene:T05.1 = done | - | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T05.2 | 02-*.md | Drago Szene 2 | Leichtes Quiz beantworten | scene:T05.2 = done | - | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T05.3 | 02-*.md | Drago Szene 3 | Erste oder zweite Antwort wählen | scene:T05.3 = done, t05_wahl | Marke und vorgemerkter Brief | 02_fensterplatz.json | Tierfolgen | geprüft (egui) |
| T05-Q | 07-loesungen.md | Drago Leicht | Quizantwort | solved:T05 = easy | gleichwertig | 02_fensterplatz.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T05-R | 07-loesungen.md | Drago Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T05 | gleichwertig | 02_fensterplatz.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B05 | 09-kleine-tage.md | Nach T05 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T06.1 | 03 | Nach H02 ohne zweite Adoption | Poststation öffnen und Datensatz abspielen | scene:T06.1 abgeschlossen | Nächste Byte-Szene verfügbar | StoryUi::station, 03_nachtschicht.json | Tierfolgen und Posteingang bis Szenenende | geprüft (egui) |
| T06.2 | 03-*.md | Byte Szene 2 | Leichtes Quiz beantworten | scene:T06.2 = done | - | 03_nachtschicht.json | Tierfolgen | geprüft (egui) |
| T06.3 | 03 | Nach T06.2 | Socke und Geste wählen, Byte wieder besuchen | t06_wahl, t06_geste | Neun Sekunden Pause, jederzeit beendbar | StoryUi::revisit | Tierfolgen und Wiederbesuche mit Stern und Nicken, Pause per Taste beendet, volle Dauer offen | geprüft (egui, Teilweg) |
| T06-Q | 07-loesungen.md | Byte Leicht | Quizantwort | solved:T06 = easy | gleichwertig | 03_nachtschicht.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T06-R | 07-loesungen.md | Byte Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T06 | gleichwertig | 03_nachtschicht.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B06 | 09-kleine-tage.md | Nach T06 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen und missing_letter_text_stays_queued_and_arrives_exactly_once, crash_between_delivery_and_dequeue_delivers_once | geprüft (Logik) |
| T07.1 | 03-*.md | Spooky Szene 1 | Über die Poststation kennenlernen | scene:T07.1 = done | - | 03_nachtschicht.json | Tierfolgen | geprüft (egui) |
| T07.2 | 03-*.md | Spooky Szene 2 | Leichtes Quiz beantworten | scene:T07.2 = done | - | 03_nachtschicht.json | Tierfolgen | geprüft (egui) |
| T07.3 | 03-*.md | Spooky Szene 3 | Erste oder zweite Antwort wählen | scene:T07.3 = done, t07_wahl | Marke und vorgemerkter Brief | 03_nachtschicht.json | Tierfolgen | geprüft (egui) |
| T07-Q | 07-loesungen.md | Spooky Leicht | Quizantwort | solved:T07 = easy | gleichwertig | 03_nachtschicht.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T07-R | 07-loesungen.md | Spooky Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T07 | gleichwertig | 03_nachtschicht.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B07 | 09-kleine-tage.md | Nach T07 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T08.1 | 03-*.md | Lotti Szene 1 | Über die Poststation kennenlernen | scene:T08.1 = done | - | 03_nachtschicht.json | Tierfolgen | geprüft (egui) |
| T08.2 | 03-*.md | Lotti Szene 2 | Leichtes Quiz beantworten | scene:T08.2 = done | - | 03_nachtschicht.json | Tierfolgen | geprüft (egui) |
| T08.3 | 03-*.md | Lotti Szene 3 | Erste oder zweite Antwort wählen | scene:T08.3 = done, t08_wahl | Marke und vorgemerkter Brief | 03_nachtschicht.json | Tierfolgen | geprüft (egui) |
| T08-Q | 07-loesungen.md | Lotti Leicht | Quizantwort | solved:T08 = easy | gleichwertig | 03_nachtschicht.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T08-R | 07-loesungen.md | Lotti Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T08 | gleichwertig | 03_nachtschicht.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B08 | 09-kleine-tage.md | Nach T08 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T09.1 | 03-*.md | Pip Szene 1 | Über die Poststation kennenlernen | scene:T09.1 = done | - | 03_nachtschicht.json | Tierfolgen | geprüft (egui) |
| T09.2 | 03-*.md | Pip Szene 2 | Leichtes Quiz beantworten | scene:T09.2 = done | - | 03_nachtschicht.json | Tierfolgen | geprüft (egui) |
| T09.3 | 03 | Nach T09.2 | Schal wählen, Pip erneut besuchen | t09_wahl | Acht Nachrichten oder neunte Naht, passendes Möbel | StoryUi::revisit, house::use_piece | Tierfolgen und Wiederbesuche mit neunter Naht, Möbeltest für beide Varianten | geprüft (egui, Teilweg) |
| T09-Q | 07-loesungen.md | Pip Leicht | Quizantwort | solved:T09 = easy | gleichwertig | 03_nachtschicht.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T09-R | 07-loesungen.md | Pip Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T09 | gleichwertig | 03_nachtschicht.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B09 | 09-kleine-tage.md | Nach T09 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T10.1 | 04-*.md | Mimi Szene 1 | Über die Poststation kennenlernen | scene:T10.1 = done | - | 04_marktgasse.json | Tierfolgen | geprüft (egui) |
| T10.2 | 04-*.md | Mimi Szene 2 | Leichtes Quiz beantworten | scene:T10.2 = done | - | 04_marktgasse.json | Tierfolgen | geprüft (egui) |
| T10.3 | 04-*.md | Mimi Szene 3 | Erste oder zweite Antwort wählen | scene:T10.3 = done, t10_wahl | Marke und vorgemerkter Brief | 04_marktgasse.json | Tierfolgen | geprüft (egui) |
| T10-Q | 07-loesungen.md | Mimi Leicht | Quizantwort | solved:T10 = easy | gleichwertig | 04_marktgasse.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T10-R | 07-loesungen.md | Mimi Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T10 | gleichwertig | 04_marktgasse.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B10 | 09-kleine-tage.md | Nach T10 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T11.1 | 04-*.md | Kitsune Szene 1 | Über die Poststation kennenlernen | scene:T11.1 = done | - | 04_marktgasse.json | Tierfolgen | geprüft (egui) |
| T11.2 | 04-*.md | Kitsune Szene 2 | Leichtes Quiz beantworten | scene:T11.2 = done | - | 04_marktgasse.json | Tierfolgen | geprüft (egui) |
| T11.3 | 04-*.md | Kitsune Szene 3 | Erste oder zweite Antwort wählen | scene:T11.3 = done, t11_wahl | Marke und vorgemerkter Brief | 04_marktgasse.json | Tierfolgen | geprüft (egui) |
| T11-Q | 07-loesungen.md | Kitsune Leicht | Quizantwort | solved:T11 = easy | gleichwertig | 04_marktgasse.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T11-R | 07-loesungen.md | Kitsune Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T11 | gleichwertig | 04_marktgasse.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B11 | 09-kleine-tage.md | Nach T11 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T12.1 | 04-*.md | Pao Szene 1 | Über die Poststation kennenlernen | scene:T12.1 = done | - | 04_marktgasse.json | Tierfolgen | geprüft (egui) |
| T12.2 | 04-*.md | Pao Szene 2 | Leichtes Quiz beantworten | scene:T12.2 = done | - | 04_marktgasse.json | Tierfolgen | geprüft (egui) |
| T12.3 | 04-*.md | Pao Szene 3 | Erste oder zweite Antwort wählen | scene:T12.3 = done, t12_wahl | Marke und vorgemerkter Brief | 04_marktgasse.json | Tierfolgen | geprüft (egui) |
| T12-Q | 07-loesungen.md | Pao Leicht | Quizantwort | solved:T12 = easy | gleichwertig | 04_marktgasse.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T12-R | 07-loesungen.md | Pao Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T12 | gleichwertig | 04_marktgasse.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B12 | 09-kleine-tage.md | Nach T12 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T13.1 | 04-*.md | Hamsti Szene 1 | Über die Poststation kennenlernen | scene:T13.1 = done | - | 04_marktgasse.json | Tierfolgen | geprüft (egui) |
| T13.2 | 04-*.md | Hamsti Szene 2 | Leichtes Quiz beantworten | scene:T13.2 = done | - | 04_marktgasse.json | Tierfolgen | geprüft (egui) |
| T13.3 | 04-*.md | Hamsti Szene 3 | Erste oder zweite Antwort wählen | scene:T13.3 = done, t13_wahl | Marke und vorgemerkter Brief | 04_marktgasse.json | Tierfolgen | geprüft (egui) |
| T13-Q | 07-loesungen.md | Hamsti Leicht | Quizantwort | solved:T13 = easy | gleichwertig | 04_marktgasse.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T13-R | 07-loesungen.md | Hamsti Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T13 | gleichwertig | 04_marktgasse.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B13 | 09-kleine-tage.md | Nach T13 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T14.1 | 05-*.md | Roki Szene 1 | Über die Poststation kennenlernen | scene:T14.1 = done | - | 05_flussbiegung.json | Tierfolgen | geprüft (egui) |
| T14.2 | 05-*.md | Roki Szene 2 | Leichtes Quiz beantworten | scene:T14.2 = done | - | 05_flussbiegung.json | Tierfolgen | geprüft (egui) |
| T14.3 | 05-*.md | Roki Szene 3 | Erste oder zweite Antwort wählen | scene:T14.3 = done, t14_wahl | Marke und vorgemerkter Brief | 05_flussbiegung.json | Tierfolgen | geprüft (egui) |
| T14-Q | 07-loesungen.md | Roki Leicht | Quizantwort | solved:T14 = easy | gleichwertig | 05_flussbiegung.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T14-R | 07-loesungen.md | Roki Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T14 | gleichwertig | 05_flussbiegung.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B14 | 09-kleine-tage.md | Nach T14 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T15.1 | 05-*.md | Kero Szene 1 | Poststation öffnen und Heft wählen | scene:T15.1 = done | - | 05_flussbiegung.json | Tierfolgen | geprüft (egui) |
| T15.2 | 05-*.md | Kero Szene 2 | Leichtes Quiz beantworten | scene:T15.2 = done | - | 05_flussbiegung.json | Tierfolgen | geprüft (egui) |
| T15.3 | 05-*.md | Kero Szene 3 | Erste oder zweite Antwort wählen | scene:T15.3 = done, t15_wahl | Marke und vorgemerkter Brief | 05_flussbiegung.json | Tierfolgen | geprüft (egui) |
| T15-Q | 07-loesungen.md | Kero Leicht | Quizantwort | solved:T15 = easy | gleichwertig | 05_flussbiegung.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T15-R | 07-loesungen.md | Kero Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T15 | gleichwertig | 05_flussbiegung.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B15 | 09-kleine-tage.md | Nach T15 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T16.1 | 05-*.md | Flocke Szene 1 | Über die Poststation kennenlernen | scene:T16.1 = done | - | 05_flussbiegung.json | Tierfolgen | geprüft (egui) |
| T16.2 | 05-*.md | Flocke Szene 2 | Leichtes Quiz beantworten | scene:T16.2 = done | - | 05_flussbiegung.json | Tierfolgen | geprüft (egui) |
| T16.3 | 05-*.md | Flocke Szene 3 | Erste oder zweite Antwort wählen | scene:T16.3 = done, t16_wahl | Marke und vorgemerkter Brief | 05_flussbiegung.json | Tierfolgen | geprüft (egui) |
| T16-Q | 07-loesungen.md | Flocke Leicht | Quizantwort | solved:T16 = easy | gleichwertig | 05_flussbiegung.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T16-R | 07-loesungen.md | Flocke Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T16 | gleichwertig | 05_flussbiegung.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B16 | 09-kleine-tage.md | Nach T16 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| T17.1 | 05-*.md | Kakao Szene 1 | Über die Poststation kennenlernen | scene:T17.1 = done | - | 05_flussbiegung.json | Tierfolgen | geprüft (egui) |
| T17.2 | 05-*.md | Kakao Szene 2 | Leichtes Quiz beantworten | scene:T17.2 = done | - | 05_flussbiegung.json | Tierfolgen | geprüft (egui) |
| T17.3 | 05-*.md | Kakao Szene 3 | Erste oder zweite Antwort wählen | scene:T17.3 = done, t17_wahl | Marke und vorgemerkter Brief sowie Wegkarte | 05_flussbiegung.json | Tierfolgen | geprüft (egui) |
| T17-Q | 07-loesungen.md | Kakao Leicht | Quizantwort | solved:T17 = easy | gleichwertig | 05_flussbiegung.json | Tierfolgen | geprüft (egui, richtige Antwort) |
| T17-R | 07-loesungen.md | Kakao Knifflig | Interaktives Rätsel, 2 Hinweise, Gemeinsam lösen | solved:T17 | gleichwertig | 05_flussbiegung.json | Rätsel, Tierweg + Hilfen + Übung | geprüft (egui und Logik) |
| B17 | 09-kleine-tage.md | Nach T17 | Brief beim nächsten Postöffnen | einmalig zugestellt | Initiale für H13 | 09_kleine_tage.json, Story::open_post | Tierfolgen | geprüft (Zustellung) |
| P01 | 07-loesungen.md | Hauptweg | Leicht/knifflig/Hinweise | solved:P01 | - | 01_main.json | Rätsel, Hauptweg + Quiz + Hilfen | geprüft (egui) |
| P02 | 07-loesungen.md | Hauptweg | Leicht/knifflig/Hinweise | solved:P02 | - | 01_main.json | Rätsel, Hauptweg + Quiz + Hilfen | geprüft (egui) |
| P03 | 07-loesungen.md | Hauptweg | Leicht/knifflig/Hinweise | solved:P03 | - | 01_main.json | Rätsel, Hauptweg + Quiz + Hilfen | geprüft (egui) |
| S1 | 06-geheimnisse.md | Saison Winter (Kalender) | Eigene Interaktion | stamp:S1 | Saisonmarke (Buchstabe) | 06_geheimnisse.json | Rätsel, Kalender + Hilfen | geprüft (egui) |
| S2 | 06-geheimnisse.md | Saison Frühling (Kalender) | Eigene Interaktion | stamp:S2 | Saisonmarke (Buchstabe) | 06_geheimnisse.json | Rätsel, Kalender + Hilfen | geprüft (egui) |
| S3 | 06-geheimnisse.md | Saison Sommer (Kalender) | Eigene Interaktion | stamp:S3 | Saisonmarke (Buchstabe) | 06_geheimnisse.json | Rätsel, Kalender + Hilfen | geprüft (egui) |
| S4 | 06-geheimnisse.md | Saison Herbst (Kalender) | Eigene Interaktion | stamp:S4 | Saisonmarke (Buchstabe) | 06_geheimnisse.json | Rätsel, Kalender + Hilfen | geprüft (egui) |
| S5 | 06-geheimnisse.md | Saison Halloween (Kalender) | Eigene Interaktion | stamp:S5 | Saisonmarke (Buchstabe) | 06_geheimnisse.json | Rätsel, Kalender + Hilfen | geprüft (egui) |
| S6 | 06-geheimnisse.md | Saison Silvester (Kalender) | Eigene Interaktion | stamp:S6 | Saisonmarke (Buchstabe) | 06_geheimnisse.json | Rätsel, Kalender + Hilfen | geprüft (egui) |
| S7 | 06-geheimnisse.md | Saison Sternennacht (Kalender) | Eigene Interaktion | stamp:S7 | Saisonmarke (Buchstabe) | 06_geheimnisse.json | Rätsel, Kalender + Hilfen | geprüft (egui) |
| G01 | 06 | H01 | Eierschale antippen | found:G01 | Pfotenstempel | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G02 | 06 | H02 | Bescheinigung umdrehen | found:G02 | Millas Rückseite | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G03 | 06 | H02 | Teekanne auf dem Bild vergrößern | found:G03 | Spiegelung vor und nach H07 | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G04 | 06 | H03 | Saal zweimal verlassen und zur Tür zurückkehren | found:G04 | Zimts Probe | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G05 | 06 | H03 | Tasse 12 im Regal umdrehen | found:G05 | Vase | StoryUi::inspect_object, Story::find_secret | Funde, crash_between_claim_and_item_leaves_one_complete_reward | geprüft (egui und Logik) |
| G06 | 06 | H04 und T10-Marke | Mimis Marke zur Tischdecke legen | found:G06 | Teppich (unter Zuhause platzierbar) | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G07 | 06 | H05 | Stumme Klaviernote spielen | found:G07 | Lunas Amulett | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G08 | 06 | H06 | Roki nach der Rosine fragen | found:G08 | Rosinenschachtel | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G09 | 06 | H09 | Blaue Umschläge übereinanderlegen | found:G09 | Herzförmiger Fleck | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G10 | 06 | H12 | Tassenstange von unten ansehen | found:G10 | Sternbilder | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G11 | 06 | Fest B | Korb betrachten und anklopfen | found:G11 | Gepolsterter Korb | StoryUi::play_scene, Story::find_secret | Funde, Fehler bei Fund, Anspruch und Gegenstand | geprüft (egui und Logik) |
| G12 | 06 | Fest A | Teller bis an die Tischkante schieben | found:G12 | Millas Leiter | StoryUi::play_scene, Story::find_secret | Funde, Wiederholung | geprüft (egui und Logik) |
| G13 | 06 | Fest C | In den Beschlag malen und Stern zeichnen | found:G13 | Antwort am Fenster | StoryUi::play_scene, Story::find_secret | Funde, Wiederholung | geprüft (egui und Logik) |
| G14 | 06 | Nach T11.3 bei Nacht | Brunnen ansehen | found:G14 | Mondvorstellung | StoryUi::inspect_object, Story::find_secret | Nachtfund, mit und ohne Guthaben | geprüft (egui) |
| G15 | 06 | T12 und T15 abgeschlossen | Beide Marken in der Küche kombinieren | found:G15 | Küchenduett | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G16 | 06 | T03 und T08 | Beide Marken auf dem Flussbild kombinieren | found:G16 | Postente | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G17 | 06 | T13 abgeschlossen | Schublade öffnen und Boden anheben | found:G17 | Foto | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G18 | 06 | T06 und T07 | Marken auf der Theaterkarte kombinieren | found:G18 | Stummer Vorhang | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G19 | 06 | H12 | Ersten Brief umdrehen und Adresse berühren | found:G19 | Türschild (unter Zuhause platzierbar) | StoryUi::inspect_object, Story::find_secret | Albumspuren, Objektaktion und Wiederöffnung | geprüft (egui) |
| G20 | 06 | Nach H12 | Handtuch oder Bett einlagern und zurückstellen, Schwelle ansehen | found:G20 | Eingangsmatte | house::set_placed, StoryUi::inspect_object, Story::find_secret | Kissen, towel_event_and_g20_only_after_commit mit Handtuch | geprüft (egui und Logik) |
| D01 | 09-kleine-tage.md | Laden öffnen | Warenkorb abbrechen | gesehen | Keine automatische Ausgabe durch die Szene | 09_kleine_tage.json | Alltag D01 | geprüft (Logik und egui) |
| D02 | 09-kleine-tage.md | Leere Geldbörse | Bezahlbares Futter prüfen | gesehen | Keine automatische Ausgabe durch die Szene | 09_kleine_tage.json | Alltag D02 | geprüft (Logik und egui) |
| D03 | 09-kleine-tage.md | Erster Lohn | Sparwunsch äußern | gesehen | Keine automatische Ausgabe durch die Szene | 09_kleine_tage.json | Alltag D03 | geprüft (Logik und egui) |
| D04 | 09-kleine-tage.md | Boutique gekauft | Halstuch ansehen | gesehen | Keine automatische Ausgabe durch die Szene | 09_kleine_tage.json | Alltag D04 | geprüft (Logik und egui) |
| D05 | 09-kleine-tage.md | Depot öffnen | Schnurrhaare wählen | gesehen | Keine automatische Ausgabe durch die Szene | 09_kleine_tage.json | Alltag D05 | geprüft (Logik und egui) |
| D06 | 09-kleine-tage.md | Rückkehr nach Abwesenheit | Rückblick öffnen | gesehen | Keine automatische Ausgabe durch die Szene | 09_kleine_tage.json | Alltag D06 | geprüft (Logik und egui) |
| D07 | 09 | Luna fragt nach Besuch | „Heute nicht“ wählen, Post erneut öffnen | d07_antwort und visit_no | Kein Besuch bei Absage, fehlgeschlagener Wahl oder verspätetem Ja | StoryUi::pick, Story::confirm_choice | Absage, failed_or_stale_choice_never_replies_or_starts_a_visit, declined_visit_never_starts | geprüft (egui und Logik) |
| D08 | 09-kleine-tage.md | Knäuel unter Möbel | Mit und ohne Foto | gesehen | Keine automatische Ausgabe durch die Szene | 09_kleine_tage.json | Alltag D08 | geprüft (Logik und egui) |
| D09 | 09-kleine-tage.md | Schneesturm draußen | Nach Hause gehen | gesehen | Keine automatische Ausgabe durch die Szene | 09_kleine_tage.json | Alltag D09 | geprüft (Logik und egui) |
| D10 | 09-kleine-tage.md | Fokus beendet | Zieltext privat halten | gesehen | Keine automatische Ausgabe durch die Szene | 09_kleine_tage.json | Alltag D10 | geprüft (Logik und egui) |
| D11 | 09-kleine-tage.md | Erwachsenes Tier trifft Baby | Besuch bestätigen | gesehen | Keine automatische Ausgabe durch die Szene | 09_kleine_tage.json | Alltag D11 | geprüft (Logik und egui) |
| D12 | 09-kleine-tage.md | Abend nach H12 mit Freigabe | Abendkarte lesen | gesehen | Keine automatische Ausgabe durch die Szene | 09_kleine_tage.json | Alltag D12 | geprüft (Logik und egui) |
| SF18 | 10-schliessfach-18.md | Nach H12 (Zettel unter Messingtasse) | Auftakt: Spur/Schale | sf.step | - | 10_schliessfach.json | Schließfach und Hauslogik | geprüft (egui) |
| M01 | 10-schliessfach-18.md | Schließfach 18 | Rätsel + Hinweise + Gemeinsam lösen | ziffer | Schlossziffer | 10_schliessfach.json | Rätsel, Schließfach + Hilfen | geprüft (egui) |
| M02 | 10-schliessfach-18.md | Schließfach 18 | Rätsel + Hinweise + Gemeinsam lösen | ziffer | Schlossziffer | 10_schliessfach.json | Rätsel, Waage + Wiederöffnung + Schreibfehler | geprüft (egui) |
| M03 | 10-schliessfach-18.md | Schließfach 18 | Rätsel + Hinweise + Gemeinsam lösen | ziffer | Schlossziffer | 10_schliessfach.json | Rätsel, Schließfach + Hilfen | geprüft (egui) |
| SF18-SCHLOSS | 10 | M01–M03 gelöst | Code 325 | solved:SF18LOCK | Schließfach offen | 10_schliessfach.json | Schließfach und Rätsel, SF18LOCK | geprüft (egui) |
| SF18-Abgeben | 10 | Finale | Abgeben | sf18_ende | Porto (Möbel, Bellen abschaltbar) | 10_schliessfach.json | Schließfach und Hauslogik | geprüft (egui) |
| SF18-Behalten | 10 | Finale | Behalten | sf18_ende | Porto (Möbel, Bellen abschaltbar) | 10_schliessfach.json | Schließfach und Hauslogik | geprüft (egui) |
| CODE-SAISON | 06/07 | 7 Saisonmarken | Buchstaben ZWEIMAL | code1 | H13 | Story::season_word | m06_geheimnisse | geprüft (Logik) |
| CODE-BRIEF | 07/09 | 17 Briefe | Initialen DUBISTHIERZUHAUSE | code2 | H13 | Story::letter_word | m09_letters_and_days | geprüft (Logik) |
| PRESSE | 06 | Nach H13 | Abgeschlossene Szene, gesammelte Marke oder Tageswahl unter „Zuhause“ auswählen und drucken | `druck_<Datum>_scene:<ID>` oder bisherige Motiv-ID | Szenenmarke mit Spielgrafik, passendem Symbol, Titel und Datum | house::use_press, life_house.rs, StoryUi::illustrated_scene | story_pieces_arrive_and_keep_state für Tageslimit. press_prints_only_completed_book_scenes_and_keeps_old_motifs für Auswahl, Wiederaufnahme und Anzeige. Windows-Sichtprüfung offen | geprüft (Logik und Albumdarstellung) |
| F01 | 08-prompts.md | Neues Ei ohne Modell | H01 bis H12 in drei eigenen Spielständen | Alle Gesten, Wege und Frühstücke | Genau ein Tier | finale_tests.rs | Frühstück | geprüft (egui) |
| F02 | 08-prompts.md | Ein Tier pro Modus | 17 Folgen in zwei Schwierigkeitsgraden, danach üben | Beide Profile | Je eine dauerhafte Marke | everyday_tests.rs | Alltag F02 und Rätsel | geprüft (egui und Logik) |
| F03 | 08-prompts.md | Babyalter | Längste Tierzeile und Kylie anzeigen | Laut und vollständige Bildunterschrift | Originalporträt | emotion_tests.rs, tests/kylie.rs | Baby | geprüft (egui und Bilddaten) |
| F04 | 08 | Luna lädt ein | Verschieben, absagen, Postweg | Ort unverändert | Kein Besuch, solo bis H13 | everyday_tests.rs | Alltag D07 und F04, Zustellung | geprüft (egui und Logik) |
| F05 | 08 | Nach dem ersten blauen Brief | Datenbank und Post neu öffnen | Zweite Zustellung bleibt ausstehend | Vorleseerlaubnis separat | StoryUi::pigeonholes | Zustellung, alle drei Wege, Prozessneustart offen | geprüft (egui) |
| F06 | 08-prompts.md | Ton aus, reduzierte Bewegung | Alle kniffligen Aufgaben mit Tastatur lösen | P03 ohne Zeitdruck | Übung separat | puzzle_tests.rs | Rätsel, Eingabe per Tab und Enter | geprüft (egui) |
| F07 | 08-prompts.md | Vor H06 und H08 | Fragen zur Glocke und Post | Frühe Fragen lokal beantworten | Keine Bestätigung der getesteten Vermutungen | dialogue.rs, window_actions.rs | Spoiler, keine Modellinferenz | geprüft (Dialogregeln) |
| F08 | 08 | Chatlernen aktiv, zwei Festvarianten und B06 | Freigabe zurücknehmen, Chatwissen löschen, beide Profile neu öffnen | Fakten, Nachrichten und Tagebuch gelöscht | Beide Geschichten und Briefe unverändert. Prüfung in generierten Dialogen offen | MemoryStore::erase_learning | Rückkehr und Datenschutz F08 | geprüft (Speicherlogik) |
| F09 | 08 | Eine Woche abwesend bei H08, P02, B06 und D07 | Rückblick berechnen und neu öffnen | Private Post versiegelt, Rätsel und Einladung bleiben offen | Buchungen entsprechen dem 24-Stunden-Vergleich | game::sim, Story | Rückkehr und Datenschutz F09 | geprüft (Logik) |
| F10 | 08 | Nach H12 | Andere Schlussbilder öffnen | Hauptschluss bleibt bei Rückblende erhalten | G11–G13 einmalig, Festmöbel bleibt | StoryUi::album, Story::find_secret | Funde, replaying_other_finales_keeps_the_save_and_finds_g11_to_g13_once, post_input_f10_all_previews_and_explicit_save | geprüft (egui und Logik) |
| KI | 08 D1–D7 | Lokale Variante optional | Sichtbare Zeile und Rollenkarte, leere oder ungeeignete Antwort | Fortschritt unverändert | Original bleibt sichtbar | story_ui.rs, dialogue.rs, local_llm.rs | Simulierte Fehlerfälle sowie local_story_roundtrip mit Qwen 3.5 9B auf CPU und GPU | geprüft (egui, lokale Inferenz separat) |
| EN | alle | Englischer Testprozess | Textpaare aller neun Dateien, T07 OHJT und SIGN | Englische Eingabe | Lösung per Bedienelement | emotion_tests.rs, puzzle_tests.rs | Englisch, keine redaktionelle Freigabe | geprüft (Textdaten und egui) |
| KYLIE | 00/08 | cat_mochi | Referenzbilder für Tray, Menü, Porträt und neun Posen | Original, Baby und Zubehör | - | tests/kylie.rs | original_kylie_without_accessories und zwei weitere Tests. Kontrolle aller Szenen im Spiel offen | geprüft (Referenzbilder) |

## Entscheidungen bei Unklarheiten

Das Schlussfoto im Album und der ausdrücklich gewählte Hauptschluss sind getrennt. Ein späterer Wechsel des Schlussbilds erzeugt keine neuen Festmöbel und entfernt keine alten. Der private Zukunftsbrief wird nur im aktiven Profil gespeichert.
