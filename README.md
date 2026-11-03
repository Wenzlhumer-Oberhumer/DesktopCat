# 🐾 Desktop Cat – Kylie, dein kleines Tamagotchi für den Windows-Desktop

**Desktop Cat** ist eine süße kleine Katze (oder eine von 17 Figuren), die unten an deiner Taskleiste links und rechts spaziert, in der Nähe ihres Katzenbetts chillt und dir ab und zu eine kleine Frage stellt. Mehr nicht – ganz ruhig und gemütlich.

## Neu in v5.0.0 – „Tamagotchi“

- **Nichts wird mehr abgeschnitten:** Schwanz, Ohren, Hüte und Effekte haben jetzt Platz (transparenter Rand, keine Maske mehr).
- **Zurück zum Kern:** IT-Support, Skripte, Windows-Tools, Sprache, Spielzimmer, Haftnotizen und das Lively-Zimmer sind entfallen. Dein Gemini-Key und dein Freundschaftsstand bleiben erhalten.
- **Ruhiges Tamagotchi:** Nur Hunger und Laune. Kein Betteln: Sie lässt nur die Ohren hängen und stellt höchstens einmal am Tag einen sanften Hinweis zu. Bleibt der PC aus, zählt höchstens ein halber Tag.
- **Beim Bett:** Mit sichtbarem Bett bleibt sie in der Nähe und schläft dort öfter; ohne Bett wandert sie über die ganze Leiste.
- **Passende Accessoires für jede Figur:** Alle 17 Figuren tragen ihre Accessoires an der richtigen Stelle, nicht passende sind gesperrt. 10 neue: Blumenkranz, Kopfhörer, Schwanzschleife, Glöckchen-Halsband, Rucksack, Erdbeermütze, Herzbrille, Fledermausflügel, Teetasse, Zauberhut.
- **Kleine Fragen:** 37 lokale Fragen (Entweder-oder, Kennenlernen, Tages-Check-in, „Erinnerst du dich?“), standardmäßig selten (höchstens 4 am Tag, nie nachts oder im Vollbild). Mit Gemini-Key kommen täglich frische Fragen dazu – höchstens 5 Gemini-Anfragen pro Tag, bei einem Limit-Fehler gibt es eine Pause bis morgen.
- **Bleibt:** Wollknäuel & Streicheln, Fotobox, Wetter- und Saison-Outfits, Freundschafts-Level mit Freischalt-Figuren, Update über GitHub.

## Gemini-Key (kostenlos)

Einstellungen → Gemini: eigenen kostenlosen API-Key von Google AI Studio eintragen. Er liegt im Windows-Anmeldeinformationsspeicher. Ohne Key funktioniert alles offline mit den lokalen Fragen.

## Starten / Bauen

`start.bat` startet aus dem Quellcode (Python 3.11+, `pip install -r requirements.txt`). `build.ps1` baut Installer und Portable-Zip.

Lizenz: GPL-3.0-or-later, siehe `LICENSE`.
