# Etappe 4 · Eine kleine Welt: Bauplan

Grundsatz: zusehen und stöbern. Nichts verwelkt, läuft ab oder geht verloren. Kylie verschwindet für nichts davon vom Desktop. Alles offline und ohne KI, DE und EN.

## Wo etwas liegt

| Teil | Datei |
| --- | --- |
| Regeln und Daten (Garten, Angeln, Kochen, Café, Bahn, Jahrmarkt, Feste, Träume) | `src/game/village.rs` |
| Zeichnungen der Orte und Traumbilder (`Canvas`, Zeit `t`) | `src/windows/village_art.rs` |
| Das Dorf auf dem Desktop: Karte, Orte, Bedienung | `src/app/village.rs`, `src/windows/desk_card.rs` |
| Musik: Stücke erzeugen und abspielen | `src/music.rs` |
| Traumblase über der schlafenden Kylie | `src/windows/dream.rs` |
| Zimmer, Fensterblick | `src/windows/house.rs` |
| Möbelbilder | `src/windows/furniture.rs` |

## Wo es spielt

Die Welt ist der Desktop. Das Dorf liegt hinter den Programmfenstern auf dem Hintergrund, Kylie läuft selbst hinein, angeklickt wird direkt im Bild. Ein kleines Kärtchen daneben zeigt Text und Knöpfe. Es gibt keinen Reiter „Dorf“ mehr. Bei Vollbild ist alles weg.

## Inhalt

Das Dorf heißt **Drüben** und liegt am anderen Flussufer. Die sieben Gassen, Milla, Herr Zimt und die Figuren der Geschichte bleiben unangetastet. Im Café sitzen eigene, neue Gäste.

- **Karte:** gemaltes Dorf nach Tageszeit, Jahreszeit und Fest. Jeder Ort ist anklickbar und als Knopf erreichbar.
- **Post:** führt zum bestehenden Reiter „Post“.
- **Markt:** sechs Zutaten, Bezahlung mit der vorhandenen Bestätigung.
- **Strand:** Angeln mit Fischbuch: acht Fische nach Jahreszeit und Uhrzeit, drei Fundstücke. Zwölf Fische am Tag kommen in den Korb, weitere schwimmen zurück.
- **Garten:** sechs Beete, sechs Sorten, Samen kostenlos.
- **Küche:** Rezeptbuch mit zwölf Gerichten. Fünf sind bekannt, der Rest kommt von Stammgästen oder durch Ausprobieren. Ein Fehlversuch verbraucht nichts.
- **Café:** sechs Stammgäste mit eigenem Aussehen, je drei kleinen Geschichten und Herzen.
- **Bahnhof:** sechs Ziele, je ein Souvenir.
- **Jahrmarkt:** Dosen, Hütchen, Paare. Vier Preise.
- **Proberaum (Bandprobe):** Kylie und drei Mitspieler, vier Spuren mit acht Schritten. Das Lied wird gespeichert und kann als Musik laufen.
- **Feste:** sechs, abgeleitet aus dem vorhandenen Saisonkalender (`seasonal_events::get_current_event`), je ein Andenken.
- **Träume:** acht Miniszenen, beeinflusst von dem, was Kylie zuletzt erlebt hat, mit Traumtagebuch.
- **Zimmer:** Wohnzimmer, Schlafzimmer, Küche, Obergeschoss (Dachschräge), Balkon (offener Blick statt Fenster).
- **Fensterblick:** bisher nur Tag oder Nacht. Neu: Himmel nach Uhrzeit mit Morgenrot, Abendrot, wandernder Sonne und Mondphase, Dämmerung je nach Monat, auch in der Vorschau.
- **Musik:** Jahreszeit bestimmt Tonart und Klang, Stimmung (munter, ruhig, schläfrig) Tempo und Dichte.
- **Möbel:** 12 geliehene Bilder ersetzen, 16 neue Stücke (6 Souvenirs, 4 Preise, 6 Festandenken). Ein Test zeichnet alle und verlangt verschiedene Bilder.

## Entscheidungen

- **Speichern:** keine neue Tabelle. Zustände in `stats` mit Vorsilbe `village:`, Waren in `inventory` (`shared`), Möbel als `item:<id>` wie bisher. Alles, was Ware oder Geld bewegt, läuft in einer Transaktion.
- **Waren getrennt vom Laden:** Zutaten, Fische und Gerichte stehen in eigenen Listen, nicht in `shop::CATALOG`. So bleiben Tagesangebote, Abwesenheitskäufe und Reisecodes unverändert. Gerichte lassen sich füttern.
- **Zimmer:** `Placed.room`; die Möbelliste bleibt eine Liste, damit jedes Stück nur einmal steht. Tapete, Boden und Lampe gelten pro Zimmer. Alte Spielstände stehen im Wohnzimmer.
- **Garten:** Wachstum über Uhrzeit, Gießen beschleunigt einmal. Reifes wartet unbegrenzt.
- **Angeln:** Zu spät geklickt heißt nur: Der Fisch winkt, die Schnur liegt noch im Wasser.
- **Café:** zwei Gäste am Tag mit Wunsch. Ein nicht erfüllter Wunsch hat keine Folgen.
- **Bahnfahrt:** eine kurze Szene zum Zusehen, eine Fahrt pro Tag, Souvenir als Möbel.
- **Jahrmarkt:** drei Spiele ohne Uhr, Preise gegen Lose. Lose gibt es für die ersten Runden am Tag, spielen kann man immer. Kein Einsatz von Münzen.
- **Feste:** Zeiträume aus dem Saisonkalender. Verpasste Feste lassen sich nachfeiern.
- **Musik:** aus, bis der Spieler sie einschaltet. Pause bei Vollbild und Besprechung, nachts nur schläfrige Stücke. Eigener Ausgang (`waveOut`, in kleinen Stücken gefüttert, damit Lautstärke und Übergänge weich sind), weil `PlaySound` nur einen Klang gleichzeitig kann. Erzeugt wird immer nur das nächste Stück, außerhalb des Hauptthreads.
- **Träume:** nur wenn Kylie schläft, klickdurchlässig, abschaltbar, Standbild bei reduzierter Bewegung.
- **Für Etappe 5:** Fänge, Gerichte, Fahrten, Feste und Träume werden mit Datum und pro Jahr gezählt (`year:<jjjj>:<was>`).
