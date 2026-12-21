# Alltag und Tierfolgen · 7.0.0

Die [Tests](../../src/story/everyday_tests.rs) laufen unter `story::tests::everyday` mit eigenen temporären Datenbanken und deaktivierter KI. Sie bedienen die gerenderten egui-Karten ohne Windows-Fenster. Die [Desktop-Auslöser](../../src/app/story_hooks.rs) erhalten kontrollierte Eingabewerte für Uhrzeit, Lage des Wollknäuels und sichtbaren Schneefall. Das Ergebnis des zentralen Testlaufs steht in der Abnahmeliste.

| ID | Test | Was der Test abdeckt |
|---|---|---|
| D01 | `d01_shop_cancel_does_not_buy` | Laden mit Strg+Tab öffnen, Korb abbrechen, Buchungen und erneutes Öffnen prüfen. |
| D02 | `d02_empty_purse_and_affordable_food` | Bezahlbare Alternative, leere Geldbörse, abgewiesener Fischkauf, unveränderter Vorrat. |
| D03 | `d03_first_payslip_after_settlement` | Schicht starten, Ende vorziehen, Lohn einmal buchen und Sparwunsch wählen. |
| D04 | `d04_boutique_only_after_confirmed_purchase` | Fehlendes Geld und Bäckerei lösen nichts aus. Erst die gekaufte Boutique mit Halstuch öffnet die Szene. |
| D05 | `d05_depot_whiskers_never_trade` | Börse deaktivieren und aktivieren, Depot öffnen, Schnurrhaare wählen. Keine Order. |
| D06 | `d06_return_only_after_absence` | Simulation und Zielprüfung vor und nach acht Stunden. Den Wochenvergleich ergänzt F09. |
| D07, F04 | `d07_f04_decline_keeps_location_and_post_open` | Luna fragt nach einem Besuch. Nach „Heute nicht“ bleiben Standort und Besuchsstatus unverändert. B06 kommt per Post. |
| D08 | `d08_yarn_under_furniture_has_photo_or_paper` | Position außerhalb und unter dem Möbel, Freigabe des Knäuels, Szene mit und ohne Foto. Die Flugbahn prüft der Test nicht. |
| D09 | `d09_visible_snowstorm_and_confirmed_homecoming` | Kein Auslöser bei null Dichte, unsichtbaren Partikeln, Sommer oder drinnen. „Nach Hause gehen“ setzt den Innenraum. |
| D10 | `d10_focus_completion_not_private_goal` | Abgeschlossener Fokus, keine Übernahme eines privaten Zieltexts in die Geschichte. |
| D11 | `d11_confirmed_baby_visit_only` | Ein Baby im Haushalt genügt nicht. Erst der bestätigte Besuch bei der erwachsenen Kylie löst die Szene aus. |
| D12 | `d12_evening_card_needs_opt_in_and_finale` | H12-Abschluss als Testvorgabe, Abendzeit und Freigabe unter „Kylies Welt → Optionen“. Keine Chat- oder Faktenspeicherung. |
| F02, F04 | `f02_f04_all_episodes_both_ways_practice_and_solo_post_to_h13` | Reguläres Spiel und Sandkasten derselben Installation. Alle 17 Folgen einmal leicht, einmal knifflig. Jeweils Gegenprobe mit dem anderen Weg und vollständigem Vergleich der Story-Daten. Beide Spiele führen nach der Postwahl in H09 ohne zweite Adoption zur Presse in H13. |

F02 bedient die Quizknöpfe in egui und prüft die kniffligen Antworten mit der Spiellogik. Der Test setzt Saisonbesuche direkt und verwendet für die Übung den Lösungsprüfer und die Speicherfunktion. Den Weg über den Übungsknopf decken die [Rätseltests](pruefung-raetsel.md) ab. Die physische Windows-Eingabe bleibt separat zu prüfen.
