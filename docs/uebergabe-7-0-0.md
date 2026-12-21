# Archiv des Zwischenstands vor dem Release

# DesktopCat 7.0.0 · Stand und Übergabe

20.12.2026 · `dev` bei `68ae5a0` plus Arbeitskopie. Seit dem [ersten Check](feedback-7-0-0.md) bei `05872b4` liegen 25 Commits und die noch uncommitteten Änderungen vor. Die 42 offenen und 39 bereits umgesetzten Punkte des Zwischenstands mit 212 Tests haben jetzt je einen konkreten automatischen Nachweis. Alle 187 Einträge in der [Abnahmeliste](story-7.0.0/ABNAHME.md) benennen den geprüften Umfang. Die Freigabe für eine Veröffentlichung steht noch aus.

## Was sich seit dem letzten Check geändert hat

- **Wiedersehen.** Alle 17 Tiere sind erneut besuchbar. 15 Tiere haben je zwei kurze Szenen mit einer eigenen Geste und Antwort. Byte und Pip behalten ihre besonderen Interaktionen mit der Pause und dem Schal. Eine Herzanimation reagiert auf die gemeinsame Handlung und erscheint bei reduzierter Bewegung sofort. Die Besuche verändern weder Wachstum noch Belohnungen. [Texte und Gesten](../src/dialogs/story_ui/reunions.rs)
- **Hauptgeschichte und Geheimnisse.** Die erste Geste kehrt beim Frühstück wieder. Das gewählte Bild zeigt Kylie, Luna und das passende Möbel. Bon und Kissenbrief bleiben im Album lesbar. Ein eigenes Fotomotiv, der gespeicherte Schluss und das verdiente Möbel sind getrennt. Das Briefpapier für ein zukünftiges Tier speichert nur auf Wunsch im jeweiligen Profil. [Drei Hauptwege, 20 Geheimnisse und Schließfach 18](story-7.0.0/pruefung-finale.md)
- **Rätsel.** Die Waage behält ihre Versuche nach Wiederaufnahme. Die Lösung und das Aufräumen der Wägungen werden gemeinsam gespeichert. Geübt werden kann auch nach dem Lösen. [Alle 35 Aufgaben, 24 leichte Varianten und 28 Aufgaben mit je zwei Hinweisen](story-7.0.0/pruefung-raetsel.md)
- **Alltag.** Das erste Halstuch gehört zur tatsächlich gekauften Boutique. Der Schneesturm braucht draußen sichtbaren Schnee. Die Abendkarte nach H12 ist optional. [Zwölf Alltagsszenen und ihre Auslöser](story-7.0.0/pruefung-alltag.md)
- **Dialoge.** Für konkrete frühe Fragen zu Glocke und Post gibt es lokale Antworten vor dem Modellaufruf. Die Originalzeile bleibt bei einer KI-Variante lesbar. Die Tests verwenden kontrollierte Antworten. Wie ein echtes Modell auf beliebige freie Fragen reagiert, bleibt offen.

## Weitere Funktionen

- **Post und Wachstum.** Ein neuer Spielstand beginnt als Ei. Nach H01 ist Kylie ein Baby. Eine erwachsene Kylie behält ihr Alter. Ein Handtuch oder eine andere neue Platzierung öffnet in H02 den Weg zum Umschlag. Bei einem Schreibfehler bleibt die Handlung wiederholbar. Auch mit einem einzigen Tier lässt sich die Poststation nutzen.
- **Folgen der Entscheidungen.** Die drei Festmöbel und die Geschenke von Luna und Pip reagieren im Haus auf Benutzung. Bei Wiederbesuchen kehrt die erste Geste zurück. Byte macht eine unterbrechbare Pause, Pip hat eine Naht zum Entdecken. G11–G13 sind an die Schlussbilder gebunden. G20 braucht nach dem Fest ein eingelagertes und erneut aufgestelltes Handtuch oder Bett. Die Presse bietet abgeschlossene Szenen als Motive an. Alte Drucke bleiben erhalten.
- **Umfang.** 13 Hauptszenen, 51 Tierszenen, sieben Saisonfolgen, zwölf Alltagsszenen und sechs Schließfachszenen ergeben 89 Szenen. Dazu kommen 35 Rätsel, 17 Briefe, 20 Geheimnisse und 19 Rollen. Die [Abnahmeliste](story-7.0.0/ABNAHME.md) trennt die Nachweise je Spielweg. Der [Spielcheck](story-7.0.0/12-spielcheck.md) enthält Spoiler und Gegenproben.
- **Emoji und Eingabe.** Native Sprechblasen verwenden die Farbebenen der installierten Windows-Schrift, soweit verfügbar. Die Schneeballmeldung zeigt eine einzelne Flocke. Zusammengehörige Zeichen bleiben beim Umbrechen, Einblenden und Löschen zusammen. Die egui-Dialoge können Symbole einfarbig darstellen. Die verfügbare Schrift entscheidet über weitere Zeichen und Flaggen. Originaltexte bleiben erhalten.
- **Haus und Wetter.** „Lass uns nach Hause gehen“ und „Lass uns nach draußen gehen“ funktionieren lokal, auch ohne „uns“. Drinnen pausieren die Wettereffekte. Draußen gelten die Schnee-Einstellungen. Der Rückblick fasst die Abwesenheit kurz zusammen und hält Einzelheiten im Journal fest.
- **Spielstände.** Konto, Bargeld, Depot, Kredite, Tiere und Inventar des Sandkastens liegen getrennt in `mochi.sandbox.db`. Die Story hat eigene Profilkennungen in `mochi.db`. Freigaben für persönliche Erinnerungen gelten gemeinsam. Bei alten Daten bleiben nicht eindeutig zuordenbare Käufe im Hauptspiel. Vor einem realen Migrationstest die gesamte Profilmappe kopieren.
- **KI.** Qwen und Gemma sind manuell wählbar. Der erste automatische Modelltest setzt die Zustimmung in der Einführung voraus. Der vollständige statische Spielweg bleibt offline verfügbar. Beim Check war weder ein GGUF im Standardordner noch ein manuell konfiguriertes Modell oder eine passende eingerichtete Laufzeit vorhanden. Es wurde kein Modell heruntergeladen und keine Leistung gemessen.

## Nachweise vom 20.12.2026

**241 verschiedene Tests bestanden**, davon 237 im Bibliothekslauf, drei für Kylies Originalgrafik und einer im separaten Windows-Lauf. Die 49 englischen Wiederholungen und die zwei Programmstarts sind nicht doppelt gezählt.

| Prüfung | Ergebnis |
| --- | --- |
| `cargo test --release --locked --offline` | 237 Bibliothekstests und drei Kylie-Referenztests bestanden. Die Bibliothek enthält 58 Tests im Story-Modul einschließlich der Alltagsszenen, 36 Tests der Postansicht und 24 Spieltests. Der Windows-Test ist im Standardlauf ausdrücklich ausgenommen. |
| Englisch | `DESKTOPCAT_TEST_LANG=en` in einem eigenen Testprozess. Alle 36 Tests der Postansicht und 13 Tests unter `story::tests::everyday` bestanden. Für die Textdaten werden alle neun Quelldateien geprüft. |
| Poststation | Zwei Durchläufe ab übersprungenem Einstieg. Alle 17 Tierfolgen mit den leichten Quiz, einmal jeweils die erste und einmal die zweite Antwort. Kakaos letzte Mitteilung, Wegkarte, 17 Marken und Briefe geprüft. Nach zweimaligem Wiederöffnen keine Doppelzustellung. |
| Speicher und Zeit | Private Testdaten gelöscht, beide Festvarianten und die statischen Briefe blieben erhalten. Sieben Tage Abwesenheit gegen einen Tag verglichen. Kein genehmigter Besuch, gelöstes Rätsel oder geöffneter privater Brief durch Abwesenheit. |
| `app::menu::popup::native_pet_menu_keeps_simulation_running` | Separat mit `--ignored --exact` bestanden. Simulierter Rechtsklick, drei Spielzeitschritte bei sichtbarem Menü, Tastaturwahl „Post“, Ortswechsel und Schneeprofile. |
| `cargo build --release --bins --locked --offline` | Beide Programme gebaut. Um 20:30 Uhr jeweils eine Kopie in einem eigenen temporären Verzeichnis gestartet. DesktopCat und DesktopCat-SeasonsOnly meldeten `SMOKE_TEST_OK` und Exitcode 0. Beide enthalten die Storydaten. Die Saisonversion bietet keinen Storyzugang. |

Die Posttests senden Eingaben an gerenderte egui-Ansichten. Beim Wiederöffnen werden die Oberfläche und die Datenbankverbindung neu erzeugt. Der native Menütest läuft dagegen mit Windows-Fenstern. Die Startprüfung endet nach fünf Aktualisierungen und überspringt Einführung, Story-Ereignisse und KI-Benchmark. Die folgenden Bilder stammen aus isolierten Renderprüfungen.

![Schneeballmeldung bei 200 Prozent Skalierung](story-7.0.0/vorschau/schneeball.png)

![Acht Möbel vor und nach der Benutzung](story-7.0.0/vorschau/moebel.png)

## Prompt für die Übernahme

> Arbeite im vorhandenen DesktopCat-Arbeitsbaum weiter. Prüfe zuerst `git status`, `git diff`, die unversionierten Tests, den [Story-Auftrag](story-7.0.0/11-umsetzungsauftrag.md) und die [Abnahmeliste](story-7.0.0/ABNAHME.md). Erhalte fremde Änderungen, Kylies Originalgrafik und den KI-freien Spielweg.
>
> 1. Spiele mit isolierten Daten ab Ei und mit einer Kopie eines älteren Profils. Prüfe H01 bis Byte mit Maus und Tastatur, sichtbares Handtuch, Neustart des gesamten Prozesses, erste Geste und Rückkehr. Vergleiche Haus, Depot, Geld und Album nach einem Wechsel in beide Richtungen mit offenen Dialogen.
> 2. Folge den vier Wegen im [Spielcheck](story-7.0.0/12-spielcheck.md). Vergleiche bei den kniffligen Aufgaben, den Schlussbildern, den Objektspuren und beiden Bonuswegen die automatische Abnahme mit der Darstellung auf dem Desktop. Prüfe, wie gut sich die Gesten der Wiederbesuche auch ohne Anleitung entdecken lassen. Kontrolliere deutsche und englische Texte, Scrollen, reduzierte Bewegung und 100, 150 und 200 Prozent Skalierung im realen Spiel.
> 3. Prüfe mit einem lokal eingerichteten Modell die Hardwarewahl, den manuellen Wechsel und den Widerruf von Freigaben. Halte die Ergebnisse getrennt vom Test ohne Modell fest. Keine ungefragten Downloads.
> 4. Führe die Tests und beide Programmstarts erneut aus. Paket, sichtbare Version und Installer sind auf 7.0.0 aktualisiert. Teste Neuinstallation und Upgrade auf einer Kopie. Der Release-Workflow läuft beim Push eines neuen passenden Versionstags.
