# Desktop Cat v5.0.0 – „Tamagotchi“-Umbau (Superplan)

Stand: 2026-11-02 · Basis: HEAD `2fceb59` (v4.0.1) · Status: **Entwurf, wartet auf Freigabe – es wurde noch nichts gebaut.**

## 1. Idee und Warum

Desktop Cat soll eine süße kleine Katze (Tamagotchi-Gefühl) sein, die unten an der Taskleiste links und rechts läuft, sich in der Nähe des Katzenbetts aufhält und sonst nur chillt. Ab und zu stellt sie dir kleine, interaktive Fragen (Gemini-Gratis-Key, lokaler Fallback). Heute ist das Programm ein ~33.000-Zeilen-Alleskönner (IT-Support, Skripte, Windows-Tools, Sprache, Minispiele …), das vom eigentlichen Charme ablenkt. Außerdem ist die Katze optisch kaputt: Schwanz, Ohren und Accessoires werden abgeschnitten.

## 2. Entscheidungen des Besitzers (so gesagt, nicht neu diskutieren)

| Thema | Entscheidung |
|---|---|
| Figuren | **Alle 15 behalten** (plus die 2 Paletten-Klone Flocke/Kakao, kosten nichts). Accessoires müssen auf jede Figur passen. |
| Umfang | **Tamagotchi + kleine Extras:** Wollknäuel & Streicheln, Fotobox, Wetter- & Saison-Outfits, Freundschafts-Level. Alles andere fliegt raus. |
| Fragen | Alle vier Typen: Kennenlernen, Entweder-oder, freies Plaudern, Tages-Check-in. |
| Version | **5.0.0** (4.0.1 ist bereits veröffentlicht). |
| Accessoires | Gemütlich-süß **und** cool-verspielt, aber **pro Figur nur, was zu ihr passt**. |
| Bett | Katze **bleibt in der Nähe** des Betts (Radius), ohne Bett wandert sie über die ganze Leiste. |
| KI | Nur der kostenlose Gemini-API-Key, nichts darf Geld kosten. |

## 3. Ziele / Nicht-Ziele / Anti-Ziele

**Ziele:** nichts wird mehr abgeschnitten; jedes Accessoire sitzt auf jeder Figur korrekt; die Katze wirkt ruhig und lebendig; Fragen sind selten, süß und nie nervig; deutlich weniger Code; Update von 4.0.x verliert weder Gemini-Key noch Freundschaftsstand.

**Nicht-Ziele:** keine neuen Funktionen außerhalb dieser Liste; kein Cloud-Dienst; kein eigener KI-Server; keine PNG-Sprites (bleibt QPainter-Vektor).

**Anti-Ziele (wäre ein Fehlschlag, auch wenn es technisch läuft):** Katze bettelt/jammert wegen niedriger Werte; Fragen unterbrechen Arbeit/Vollbild/Nacht; Klicks auf leere Fläche neben der Katze werden verschluckt; Gemini-Kosten oder Quota-Überschreitung; Nutzer verliert Key oder Fortschritt.

## 4. Befunde aus dem Code-Review (Belege)

**Schnitt-Bug (Ursache):** `pet_window.py:583-586` `setMask(Ellipse)` mit Mittelpunkt (80,85), rx 62, ry 69 in der 160×160-Zeichenfläche. Bei einem Top-Level-Fenster schneidet `setMask` auch das **Zeichnen** ab. Betroffen: Kylies Ohrspitzen, Schwanz (14,5 px breit, bei y≈104-115 ab x<22 weg), eingerollter Schlaf-Schwanz, Bodenschatten, Drago-Hörner, Partyhut, Denkwolke, Zzz, Herzen, Sparkles, Mikro-Badge. **Auch ohne Maske** ragen Konfetti (x −19…179), Musiknoten (y≈−13) und die Flugwolke (y≈165) aus der Fläche → Zeichenfläche braucht Padding.

**Weitere Fehler:** Katzenbett-Dock nutzt feste −10/−65 (`furniture.py:75`), passt nur bei scale 1.0; `new_year`-Accessoire hat „20/26“ fest im Code (`pet_sprites.py:4015`); Text-Accessoires werden gespiegelt gezeichnet, wenn die Katze nach links schaut; `earmuffs` steht doppelt in `ACCESSORY_NAMES`; zwei verschiedene `HEAD_SLOT_PRIORITY`-Listen (`accessories.py:32`, `pet_sprites.py:3806`); Brille und Hut teilen einen Slot; `cozy_scarf`/`knitted_cardigan` übermalen sich; Leerlauf zeichnet mit 40 fps neu (`_signature` liefert `object()`, `pet_window.py:918`); Hover-Streicheln schreibt die Config bei jedem Streicheln (`pet_care.py:173`); Bedürfnis-Zerfall zählt PC-Ausschaltzeit mit → nach dem Wochenende „bettelt“ sie.

**Figuren/Accessoires (17 Figuren = 15 eigene + 2 Klone):** `draw_accessories` wendet für alle außer Spooky die Katzen-Kopftransformation an (`pet_sprites.py:4506-4511`). Fehlpassungen:
- Bunny, Fuchs, Panda, Waschbär, Frosch (+ beide Klone): Kopf nur verschoben, nicht gedreht → Hüte/Brillen kippen bei `head_rot` (bis ±14°) ohne Kopf.
- Bunny: Kopf nur 54 px breit, Brille ragt heraus, `head_top` 48 liegt über dem Kopf.
- Frosch: Augen bei y=56, Anker bei 68 → Brille unter den Augen, Beanie überdeckt Glupschaugen.
- Hamster: kein Kopf-Transform, Hut schwebt, Brille neben den Augen, Hals-Anker auf den Backen.
- Spooky: schwebt (`float_y` ±6,5), Accessoires ignorieren das; eingebauter Zauberhut kollidiert mit jedem Kopf-Accessoire.
- Drago: Hörner kollidieren mit Nacht-/Santamütze. Pinguin: Brille wirkt zu breit.

**Gemini-Ist:** Automatische Fragen nutzen Gemini **gar nicht** (lokaler Pool, 19 Einträge, `pet_interactions.py:24-87`). `gemini.ask` kaskadiert bei 403/404/429/5xx durch 3 Modelle (ein 429 kann 3 Anfragen kosten), kein Tageszähler, kein Cache. Free-Tier-Limits **nicht verifiziert** – in AI Studio prüfen.

## 5. Zielarchitektur

**Bleibt (Kern):** `pet_window` (entschlackt), `pet_sprites`, `speech_bubble`, `interaction_card`, `pet_interactions`, `furniture` (Bett), `pet_care`, `config`, `paths`, `i18n`, `version`, `sound_effects`, `gemini`, `auth_manager`, `updater`, `update_ui`, `memory_store`, `accessories`, `seasonal_events` (nur Saison-Accessoires), `character_tree_dialog` (wegen Freundschafts-Freischaltung, ohne Lively-Import), `fun.py` (nur Level/Freundschaft + Fotobox), `daily.py` (nur `should_ask_curious`, `bedtime_due`), Wollknäuel/Laser-Code (aus `play_coordinator`/`minigames` herausgelöst), `settings_dialog` und `onboarding` (stark gekürzt).

**Entfällt:** `tools`, `agent_brain`, `custom_scripts`, `scripts_dialog`, `it_guide`, `guide_overlay`, `voice_recorder`, `voice_tts`, `lively_wallpaper`, `wallpaper_worker`, `assets/lively_room`, `minigames` (Rest), `play_stories`, `game_room` (Dialog), `play_coordinator` (Rest), `sticky_notes`, `fun_dialogs` (Karteikarten/Fokus), `my_data_dialog` (nur „Meine Daten löschen“ bleibt in Einstellungen), `chat_history` (stark vereinfacht oder weg). Abhängigkeiten `edge-tts`, `python-docx`, `python-pptx`, `docx2pdf` fliegen aus `requirements.txt`.

**Fallen beim Entfernen:** `pet_window` importiert `tools` (:22, Nutzung :1426) und `gemini` (:1333); `play_coordinator` importiert `main` (:86); `character_tree_dialog` importiert `lively_wallpaper`, `set_character` öffnet den Baum (:315-317); `main.py` hängt am Fokusmodus und `_is_fullscreen_foreground` (:1388); jede dritte automatische Frage bietet ein Spiel an (`main.py:1425-1439`) → raus.

## 6. Umsetzungsphasen (jede einzeln lauffähig, einzeln committen, Tests nach jeder Phase grün)

**Phase 0 – Sicherung (S).** Branch `v5-tamagotchi`, Tag `v4.0.1-final`, Testbasis festhalten (heute 321/321 grün).

**Phase 1 – Nichts mehr abschneiden (M).** (Entscheidung des Besitzers: **kein separater Hotfix**, alles kommt gemeinsam als 5.0.0 raus.)
1. `setMask` entfernen, auf Windows testen, ob Klicks auf Alpha 0 durchgehen (`WA_TranslucentBackground`). Fallback: Maske aus Körper+Kopf+`QPainterPathStroker`-Schwanz+Accessoire-Bounds, nur bei Zustands-/Accessoire-Wechsel neu berechnen.
2. Konstante `PAD` (≈24 BASE-px/Seite), `p.translate(PAD,PAD)` in `paintEvent`, eine Hilfsfunktion für alle Fenster↔Welt-Umrechnungen. Nachziehen: `_ground_y`/`FLOOR*scale` (:493), `_room_surfaces` (:506), `head_anchor` (:608), Blickpunkt `hy` (:887), `_x_bounds` (:570), `furniture.get_dock_position` (skalierungsfest!), `fun.photo_crop_rect`, Fotobox-Selfie (`main.py:2243`).
3. Sprechblase: Höhenbegrenzung, Pfeil-Versatz bei `_arrow_top`-Wechsel korrekt, nicht das Gesicht verdecken.
4. Tests anpassen: `test_v400_pet_window_hit_mask…`, `test_throw`, `test_room_perches`, `test_bed_visibility`.
*Abnahme:* Screenshot-Raster aller 17 Figuren in allen Posen (idle, walk, sleep, Schwanz-Extremwerte, Effekte) – kein Pixel am Fensterrand abgeschnitten; Klick neben die Katze erreicht das Fenster darunter.

**Phase 2 – Accessoire-Rig für alle 17 Figuren (L).**
- Jede Figur liefert in `pose` ihre echte Kopf-Transformation (`pose.head_xform`) und `pose.tail_path`; `draw_accessories` benutzt genau diese statt der Katzen-Annahme.
- Anker pro Figur (Kopf-lokal): `head_top, ear_l, ear_r, eye_l, eye_r, cheek`; (Körper): `neck, paw_front, back, tail_tip`. Spooky: `float_y` einbeziehen.
- Slots getrennt: `hat / eyes / neck / body / held / tail` → Sonnenbrille + Mütze gleichzeitig möglich; feste Zeichenreihenfolge statt Übermalen.
- **Kompatibilitätsmatrix** `ACC_ALLOW[figur]`: z. B. Spooky/Drago ohne zusätzliche Hüte (eigener Hut/Hörner), Roboter ohne Schal (Hals = Gelenk) aber mit Antennen-Deko, Pinguin Schal+Mütze aber keine breite Brille, Frosch Brille über Augen, Hamster/Bunny Anker neu setzen.
- Bugfixes: `earmuffs`-Duplikat, einzige `HEAD_SLOT_PRIORITY`, Jahreszahl aus `date.today()`, Text-Accessoires nicht spiegeln, Pfoten-Anker für Schirm/Fächer.
- *Abnahme:* automatisch erzeugtes Rasterbild **Figur × Accessoire** (Erweiterung von `tools_dev/save_screenshots.py`) – du sichtest es einmal, danach Golden-Test (Pixelvergleich mit Toleranz).

**Phase 3 – Neue Accessoires (M).** 6–10 neue, nur für passende Figuren freigegeben: Blumenkranz, Mini-Kopfhörer (Noten-Effekt), Schwanzschleife (`pointAtPercent(0.9)`), Glöckchen-Halsband (schwingt), Mini-Rucksack, Erdbeermütze, Herzbrille (`_heart_path` existiert), Fledermausflügel (Halloween), Teetasse in der Pfote, Zauber-/Piloten-/Kronen-Varianten (cool-verspielt). Saison-/Wetter-Automatik über `seasonal_accessory` bleibt.

**Phase 4 – Entschlacken (L).** Reihenfolge: (a) `tools`-Import aus `pet_window` lösen; (b) Wollknäuel/Laser aus `play_coordinator`/`minigames` extrahieren, Rest löschen; (c) Fotobox + Level aus `fun.py` herauslösen; (d) Module aus §5 löschen; (e) `main.py` ausdünnen (>15 Timer, Hotkeys, Voice, Vision, Routinen, Menüs, Tray); (f) `settings_dialog`/`onboarding` kürzen (Name, Figur, Accessoires, Gemini-Key, Fragenhäufigkeit, Autostart, Daten löschen). Tests: komplett löschen `test_cli_loop, test_cli_protocol, test_confirm, test_new_tools, test_it_guide, test_v250, test_play_coordinator, test_play_stories, test_play_store, test_game_room, test_wallpaper_ui, test_room_visuals`; anpassen `test_memory_store, test_onboarding, test_name_kylie, test_i18n, test_v223, test_v300, test_v301, test_v302, test_v307, test_v240, test_v321, test_v400, test_friendship_progress`.

**Phase 5 – Tamagotchi-Verhalten (M).**
- Bedürfnisse: nur **Laune/Kuscheln** und **Hunger**; Hygiene/Waschen entfällt (*Annahme, siehe §8*). Zerfall pro Stunde wie bisher, aber Offline-Zeit bei ~8 h gedeckelt, Minimum 30 %.
- Niedrige Werte = nur Mimik (Ohren hängen, leerer Napf neben dem Bett), kein Betteln, max. 1 sanfter Hinweis/Tag.
- Füttern füllt auf, Streicheln hebt Laune; Speichern gebündelt (≤ 1×/60 s).
- Wandern: mit sichtbarem Bett ±250 px um das Bett, müde → Bett, kuschelt sich ein; ohne Bett frei über die Leiste. (`_start_walk`, `pet_window.py:823-835`.)
- Leerlauf: Neuzeichnen nur bei Änderung (`_signature` korrekt), Ziel ≤ 10 fps im Idle.

**Phase 6 – Fragen (M).**
- Basis: lokaler Pool (erweitern auf ~40 süße Fragen, vier Typen: Entweder-oder 2 Buttons · Kennenlernen/Freitext · Check-in mit 3 Emojis · „Erinnerst du dich?“ mit gespeichertem Fakt).
- Gemini optional: **max. 1 Anfrage/Tag**, erzeugt ~5 Fragen als JSON, werden gecacht und über den Tag verteilt; Freitext-Antwort bekommt 1–2 Sätze Reaktion in Katzenstimme (zählt aufs Tagesbudget). **Kein Modell-Kaskadieren bei 429** → bis morgen lokal weitermachen. Tageszähler in der Config.
- Gedächtnis: höchstens ~30 Fakten, neueste 5 als Kontext. Löschen in den Einstellungen.
- Standard-Häufigkeit „calm“ (≤4/Tag, ≥90 min Abstand), nie nachts 23–7, nie Vollbild/Fokus, Karte verschwindet nach 90 s ohne Antwort, 1 h Pause per Klick. Kein Spielangebot mehr.

**Phase 7 – Migration & Installer (S–M).**
- Config: `pet.character` auf unbekannte Figur → `cat_mochi`; `fun.worn` und `daily.interaction_frequency` bereinigen; alte Schlüssel bleiben harmlos (`config._merge`).
- **Nicht ändern:** Mutex `MochiDesktopPetMutex`, Installer-AppId, Credential-Ziel `Mochi/GeminiApiKey` (sonst Key weg).
- Lively: vor dem Entfernen einmalig `restore_original_wallpaper` ausführen, dann `--sync-wallpaper` (`mochi.iss:57`) und `lively_room` (:43) entfernen.
- Installer: `[InstallDelete]` für `{app}\_internal`, damit keine Alt-DLLs liegen bleiben; `mochi.spec` prüfen (`win32timezone`).
- Update-Karte/Changelog sagt klar, welche Funktionen entfallen sind.

**Phase 8 – Release 5.0.0 (S).** `version.py` = 5.0.0, README neu (kurz!), Build, Smoke-Test auf sauberem Windows 11 (Installieren → Katze erscheint → Update von 4.0.1 behält Key/Level → Deinstallation sauber).

## 7. Risiken

Mittel-hoch: Phase 2 (17 Figuren pixelgenau, viel Handarbeit – 6 Figuren haben gar keine Kopfrotation); Phase 4 (versteckte Importe, ~die Hälfte der Tests bricht). Klick-Durchlass ohne Maske ist **nicht auf Windows getestet** (Fallback vorgesehen). Free-Tier-Limits von Gemini nicht verifiziert. Nutzer, die Skripte/IT-Support/Voice mochten, verlieren sie – deutlich kommunizieren.

## 8. Annahmen (meine Entscheidungen, bitte prüfen)

1. Hygiene/Waschen entfällt, es bleiben Hunger + Laune.
2. Karteikarten, Fokus-Statistik, Haftnotizen, Chatverlauf-Browser, Spielzimmer-Hub fliegen raus.
3. Freies Plaudern läuft über Antwortkarte/Eingabefeld **ohne** Tool-/Agent-Funktionen (kein Windows-Steuern mehr).
4. Gemini-Tagesbatch (1 Anfrage/Tag) statt Anfrage pro Frage, um das Gratis-Kontingent zu schonen.
5. ~~Hotfix 4.0.2~~ – vom Besitzer abgelehnt: alles gemeinsam als 5.0.0.
6. Die 2 Paletten-Klone (Flocke, Kakao) bleiben als Figuren Nr. 16/17.

## 9. Was der Builder selbst entscheiden darf

Konkrete Pixelwerte der Anker, Optik der neuen Accessoires im vorgegebenen Stil, Wortlaut der Fragen (deutsch, süß, kurz), interne Modulaufteilung beim Entschlacken.

## 10. Prüfstrategie

Nach jeder Phase: `QT_QPA_PLATFORM=offscreen python tests/run_tests.py` grün, App startet, `buddy.log` ohne Traceback. Zusätzlich: Screenshot-Raster (Phase 1+2), Golden-Test Figur×Accessoire, Test „Tageszähler verhindert zweite Gemini-Anfrage“, Test „Offline-Zerfall gedeckelt“, Test „Wandern bleibt im Radius ums Bett“.
