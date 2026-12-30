# Desktop Cat · Prompt für die Übernahme

Arbeite auf `dev` weiter. Prüfe zuerst `git status -sb`, `git diff` und `gh release list -L 3`. Erhalte fremde Änderungen, Kylies Originalgrafik und den Offline-Spielweg. Koordiniere Sol für UI und Terra für Logik und Tests.

## Stand

- [x] 9.0.0 bündelt Gefühle, Zimmereditor, Wirtschaft, die letzte Fähre, Spielstände und Windows-Controller. [Versionshinweise](docs/release-notes-9.0.0.md) und [lokale Abnahme](docs/qa-9.0.0.md). [Release v9.0.0](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/releases/tag/v9.0.0) von `b319fe2` über `rasppi-5-desktopcat` veröffentlicht. [CI](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/actions/runs/52720759729), [Release](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/actions/runs/52720764796), Installationsskript und Pages bestanden. Alle vier öffentlichen Pakete mit GitHub und SHA-256-Datei abgeglichen. Windows-Setup SHA-256 `c104aadcfd3d700d44afbeca03cfd339ee51b4f68cb1d185b28d740fee2fa6ac`. Web meldet 9.0.0.
- [x] 422 Standardtests und 13 separate Tests bestanden. Isoliertes Windows-Upgrade 8.5.1 → 9.0.0 bestanden. Dialogtest nur mit separatem Software-OpenGL erfolgreich.
- [ ] Für die nächste Version einen Grafik-Fallback bei fehlendem OpenGL 2 prüfen und XInput an einem echten Controller testen. Im Workflow install-script.yml vor dem zweiten Update auf den tatsächlichen Start und das Ende des Testprozesses warten. Der erste Lauf war an einer noch aktiven Sperre gescheitert, die Wiederholung war erfolgreich.

- [x] [8.5.1](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/releases/tag/v8.5.1) ist über `rasppi-5-desktopcat` veröffentlicht. [CI](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/actions/runs/52556363117), [Release](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/actions/runs/52556367967), Installationsskript und Pages bestanden. Alle vier öffentlichen Downloads stimmen mit den GitHub-Digests und den SHA-256-Dateien überein. Web-App meldet 8.5.1. Windows-Setup SHA-256 `f57597020a53806edb807c784638bdecf43e8485075ad78d6f1db3b8f1db59db`.
- [x] 406 lokale Standardtests bestanden, 13 optionale Tests ausgenommen. React-Formular separat in Edge auf Deutsch und Englisch getestet. Upgrade 8.5.0 → 8.5.1 mit lokalen Windows-Binärdateien in einem isolierten Ordner, 23 Dateiprüfungen, Starts beider Programme, Sperren und Deinstallation erfolgreich.

- [x] [8.4.0 „Kylie im Mittelpunkt“](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/releases/tag/v8.4.0) veröffentlicht. [Release](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/actions/runs/52492488353) auf allen vier Plattformen erfolgreich, Veröffentlichung durch `rasppi-5-desktopcat`. Die öffentlichen Downloads stimmen mit den GitHub-Digests und den SHA-256-Dateien überein. Web-App meldet 8.4.0. [Separater CI-Lauf](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/actions/runs/52492483746) · [Abnahme](docs/abnahme-8.4.0.md) · [Versionshinweise](docs/release-notes-8.4.0.md).

- [x] [7.0.0](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/releases/tag/v7.0.0) veröffentlicht. CI, Pi, öffentlicher Setup-Download und SHA-256 geprüft.
- [x] [7.1.0](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/releases/tag/v7.1.0) veröffentlicht. Im Chat unter **Python-Helfer → Gespeicherte Projekte** lassen sich Python- und React-Projekte erneut öffnen. Keine automatische Ausführung.
- [x] [Release-Lauf](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/actions/runs/50837281651) und CI erfolgreich. Der Pi hat zehn Dateien veröffentlicht, darunter beide Update-Patches von 7.0.0. Öffentlicher Setup-Download gegen GitHub und die SHA-256-Datei geprüft.
- [x] 7.2.0 veröffentlicht: leichte KI-Modelle Gemma 3 1B und LFM2.5 1.2B, eigene VC++-Laufzeit, Dialog- und Emoji-Fehler behoben. Auf einem echten schwachen Laptop noch nicht getestet.
- [x] [7.3.0](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/releases/tag/v7.3.0) veröffentlicht: Kylie erinnert sich an Entscheidungen, Hilfestufen, Zimmeralbum, einfacherer Schneemann. CI, Pi, Update-Test von 7.2.0 und SHA-256 des öffentlichen Setups geprüft. 8.0.0 entsteht auf `feat/8.0.0`, Plan in `docs/plan-8-0-0.md`.
- [x] [8.0.0](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/releases/tag/v8.0.0) veröffentlicht: Etappen 1 bis 5 aus dem [Plan](docs/plan-8-0-0.md). CI, Pi, Update-Test von 7.3.0 und SHA-256 der drei öffentlichen Programme geprüft. Offene Handprüfungen stehen im Plan.
- [x] [8.1.0](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/releases/tag/v8.1.0) veröffentlicht (Run `51783646782`, SHA-256 geprüft): 14 lokale Modelle (11 Google-Gemma-Varianten) mit Post-Update Auto-Reconcile/Auto-Downgrade, optionales lokales Vision (`mmproj`), Spezies-Sounds, Musik-Reaktionen, globale Hotkeys, Saison-Welt 2.0 (Live-Wetter, Maus-Wind, Pfotenabdrücke, Tag/Nacht-Lichter, Monitor-Filter, App-Blacklist, eigene Hintergrundbilder), Seifenblasen- & Schneeball-Minispiele sowie Desktop-Notizzettel.
- [x] [8.2.0](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/releases/tag/v8.2.0) veröffentlicht (CI `51943046866` & Release `51945120038`, Pi `publish`, Pages HTTP 200 & SHA-256 geprüft): eine einzige Windows-Setup-EXE (`DesktopCat-Setup-8.2.0.exe` ohne Legacy-EXEs/Patches), robuste Einstellungs-Erhaltung (inkl. „Kein Schnee / Partikel aus“), macOS-DMG, Linux-/Chromebook-tar.gz, ChromeOS/Browser-PWA (GitHub Pages) und Android-APK mit Floating-Overlay & Auto-Updater.
- [x] [8.3.0](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/releases/tag/v8.3.0) veröffentlicht (CI `52126492211`, Release `52128638482`, SHA-256 der vier öffentlichen Pakete und Web-App geprüft): Etappe 6 mit Spielstand-Umzug, Mods als reine Daten, Spar- und Ruhemodus, größerer Schrift, Farben für Farbenblinde und Tastaturbedienung. Messwerte und offene Handprüfungen in [docs/etappe-6.md](docs/etappe-6.md).
- [x] [8.3.1](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/releases/tag/v8.3.1) veröffentlicht (CI `52185733666`, Release `52186782614`, SHA-256 der vier öffentlichen Pakete und Web-App geprüft; Update 8.2.0 → 8.3.1 isoliert getestet): Möbel, Körbchen und Post-Türchen wachsen mit dem Bildschirm, Kylie schläft im Körbchen, Namensschild am Rand lesbar.
- [x] Versionierung über `version.ps1`. Für 7.1.0 bereits erledigt.

## 8.5.0 · Budget-PCs

- [x] [8.5.0](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/releases/tag/v8.5.0) für vier Plattformen über den Pi veröffentlicht. [Release und Pages](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/actions/runs/52498486617) bestanden, alle öffentlichen Pakete mit GitHub und SHA-256-Dateien verglichen. Separater macOS-CI-Job abgebrochen, macOS-Release-Build erfolgreich.

- [x] Gemma 3 1B und LFM2.5 1.2B mit Qwen3 0.6B und Qwen3 1.7B verglichen. [Messwerte und Grenzen](docs/qa-8.5.0.md) · [Versionshinweise](docs/release-notes-8.5.0.md).
- [ ] Auf PCs mit 4 und 8 GB RAM ohne dedizierte GPU die Zeit bis zum ersten Wort, Ausgabetempo, Spitzenverbrauch und Bedienbarkeit des Spiels während der Antwort messen.
- [x] Erster Leistungstest auf kleinen PCs mit höchstens einem Modelldownload, Größenanzeige, optional nur vorhandene Modelle. Die Speicherplanung wurde mit simulierten 4 und 8 GiB geprüft.
- [x] Modellwechsel mit Chatverlauf, Guthaben und Freigaben getestet. Modelle ohne Bildanalyse sind gekennzeichnet.
- [x] Vier deutsche Vergleichsaufgaben im CPU-Modus getestet. Storyhinweise über „Rätseltipp“ und eindeutige Einladungen nach Hause laufen direkt über Spiellogik.
- [ ] Auf einem schwachen Laptop fünf Minuten ruhiges Eco gegen aktives Eco vergleichen. Verbrauch, Temperatur und Reaktion bei Mausbewegungen während eines laufenden Chats protokollieren.

## Abnahme 7.1.0

- [x] DE/EN bei 360 × 320 Punkten. Beide Projekttypen in neuen Testprozessen offline geöffnet, Liste aktualisiert, Start, Stopp und erneute Freigabe geprüft.
- [x] `cargo test --release --locked --offline` mit 254 bestandenen Tests. Vier von sechs ausgelassenen Integrationstests separat bestanden. Die zwei sichtbaren Windows-Fenstertests wurden nicht wiederholt.
- [x] Isoliertes Setup mit verifizierten Originalprogrammen von 7.0.0 auf 7.1.0 aktualisiert, 22 Hashes, vier Starts, Sperren und Deinstallation geprüft. Wiederholen mit `./installer/test-isolated.ps1 -Iscc $iscc -PreviousVersion 7.0.0 -PreviousDir target/qa-700`.
- [x] Lokale Story, Chat und Abschalten mit Gemma 4 E4B und Qwen 3.5 9B geprüft. Bei 20 angeforderten GPU-Schichten auf diesem PC 32,1 bzw. 18,9 Token/s. Qwen hat zusätzlich Python-Code erzeugt.

## Als Nächstes

### P1 · Vor der nächsten Veröffentlichung

- [x] (7.2.0) **Emoji in Sprechblasen und Menüs.** Die Sprechblase über der Katze (tiny-skia) zeigt Emoji als `□□` (z. B. „□□ Ball erst 24 %, …“). Auch im Onboarding Schritt 4 erscheint `□` neben „KI-Gehirn & Lokales Gedächtnis“. Farbige Emoji über Segoe UI Emoji (DirectWrite/Direct2D oder eine Glyphen-Rasterung als Fallback) in Blase, Popup-Menü und egui-Dialogen; Test, der `has_glyphs` für typische Spieltexte prüft.
- [x] (7.2.0) **Dialoge öffnen nicht beim ersten Start.** Gesehen am 20.12. mit frischem Profil (`DESKTOPCAT_DATA_DIR`): Nach „Los geht's“ im Onboarding öffneten weder Post (inklusive automatischem Ei-Angebot) noch Kylies Welt oder Einstellungen. Kylie lief weiter. Parallel lud der erste KI-Leistungstest Gemma 4 E2B (2,5 GB). Nach einem Neustart öffnete die Post sofort. Verdacht: Der Dialog-Thread blockiert beim ersten Life-Frame, solange der Leistungstest läuft (Sperren in `local_llm` / `Config` / `MemoryStore` prüfen). Der Headless-Test `fresh_profile_first_open_does_not_hang` deckt es noch nicht ab. Nachstellen: frisches Profil, Onboarding durchklicken, sofort „Post“ im Rechtsklickmenü wählen.
- [x] (7.2.0) **Zweite Review-Runde der Story-Welle** wurde abgebrochen, bevor ihre Funde gegengeprüft waren. Die 29 Funde der ersten Runde sind in `68ae5a0` behoben. Eine Runde über `git diff 05872b4..68ae5a0` (Engine, Story-UI, Hooks, Wirtschaft, Inhalte) prüft, ob diese Fixes neue Fehler eingebaut haben.

- [x] React-Formular mit tests/react-form.cjs in Edge 159 auf Deutsch und Englisch geprüft. Die vorhandenen Meldungen für ungültige Eingaben und gestoppte Werkzeuge funktionieren.
- [ ] Frisches Windows ohne Python, Node und npm testen. Installation ablehnen, erneut anfordern, erlauben und nach Neustart offline arbeiten.
- [x] React 18.3.1 mit npm im leeren Profil installiert und mit der Rust-Laufzeit in Edge auf Deutsch und Englisch getestet. Nach Stopp erreichte der alte Tab den Server nicht mehr. Details in [Laufzeittest](docs/qa-710-runtime.md).
- [ ] Update aus der laufenden Version testen. Vorher und danach Haustiere, Homes, Guthaben, Post und Projekte vergleichen.
- [x] 8.5.1 prüft Verbindungsabbruch, unerwartete Größe, falsche SHA-256, gesperrte Zieldatei und erfolgreichen zweiten Versuch im isolierten Updater-Test. Das vorhandene Setup bleibt bei Fehlern erhalten. Eine laufende Installation und echte Spielstände werden bei diesem Test nicht angefasst.
- [ ] GitHub-Runner nach längerer Pause auf Erreichbarkeit prüfen. Bei Fehlern Registrierungsstatus, Timer und Workflow-Labels vergleichen.
- [ ] Zeitbedarf der Windows-Tests messen. Die langsamsten Oberflächentests beschleunigen und die Abdeckung beibehalten.

### P2 · Vorschläge für Spiel und Geschichte

- [x] (7.3.0) Nach der Rückkehr genau eine kurze Zusammenfassung mit Käufen, Besuchen und Kontostand zeigen. Details aufklappbar machen.
- [x] (7.3.0) Kylie nach wichtigen Entscheidungen am nächsten Spieltag darauf zurückkommen lassen. Pro Ereignis nur eine Reaktion speichern.
- [x] (7.3.0) Bei Tierbesuchen eine kleine gemeinsame Handlung anbieten, etwa Tee kochen oder eine Schneekugel basteln.
- [x] (7.3.0) Für jedes Tier eine Lieblingsspeise mit einer kurzen Erinnerung verbinden. Vorlieben beim selbstständigen Einkauf berücksichtigen.
- [x] (7.3.0) Das letzte Rätsel im Briefalbum wiederfinden. Schon gelesene Hinweise bleiben nach Neustart sichtbar.
- [x] (7.3.0) Bei schweren Rätseln drei Hilfestufen anbieten. Erst die letzte darf die Lösung verraten.
- [x] (7.3.0) Für beide Bonusenden je eine neue Begegnung schreiben. Die Szene auch ohne lokale KI vollständig spielbar machen.
- [x] (7.3.0) Im Album für unentdeckte Geheimnisse auf Wunsch einen vagen Hinweis anzeigen. Namen und Fundort verborgen halten.
- [x] (7.3.0) Für jedes Alter eine eigene Reaktion auf einen neuen Gegenstand testen. Kylies ursprüngliche Silhouette erhalten.
- [x] (7.3.0) Ein Fotoalbum mit lokal gespeicherten Zimmeransichten anbieten. Vor dem Speichern eine Vorschau zeigen.

### P2 · Vorschläge für Desktop, Zimmer und Wirtschaft

- [ ] Wandfang für Lieblingsmöbel ergänzen. Rückgängig und Wiederholen sind ab 9.0.0 im Editor vorhanden.
- [ ] Bei Monitorwechsel Möbel, Katze und Sprechblasen auf der sichtbaren Arbeitsfläche halten.
- [ ] Bei 125, 150 und 200 Prozent Skalierung Emoji-Sequenzen, Hauttöne und lange deutsche Menütexte prüfen.
- [ ] Schneemenge und Fallgeschwindigkeit als eigene Presets speichern. Beim Wechsel ins Haus alle Außenpartikel ausblenden.
- [ ] Akkumodus mit niedrigerer Bildrate und weniger Partikeln messen. Der Spielverlauf muss gleich bleiben.
- [ ] Vor größeren Käufen zeigen, welches Tier zahlt und wie viel Bargeld oder Kontoguthaben übrig bleibt.
- [ ] Für automatische Einkäufe pro Tier ein Tageslimit und eine geschützte Reserve anbieten.
- [ ] Die letzte Woche im Haushaltsbuch nach Tier, Bargeld und Karte filtern.
- [ ] Für erwachsene Tiere Gewinne und Verluste bei Miaucoin getrennt von Einzahlungen darstellen.
- [ ] Alle Kernmenüs mit Tastatur testen. Escape soll immer genau eine Ebene schließen.

### P3 · Vorschläge für lokale KI und Werkzeuge

- [ ] Projekte benennen, durchsuchen und favorisieren. Ordnernamen und gespeicherte Dateien unverändert lassen.
- [ ] Eine neue Codefassung mit der alten vergleichen. Zurücksetzen nur nach bewusster Auswahl.
- [x] JSON-Eingaben und Markierung vor dem Absenden in Edge in beiden Sprachen geprüft.
- [ ] Bei Modellwechsel Ladezeit, Speicherbedarf und Antworttempo im gleichen Test vergleichen.
- [ ] Jede gelernte Erinnerung mit ihrer freigegebenen Quelle anzeigen. Beim Widerruf Behalten oder Löschen anbieten.
- [ ] Modell-Downloads nach Verbindungsabbruch fortsetzen und vor der Aktivierung die Integrität prüfen.
- [ ] Bei fehlender KI alle vorhandenen Projekte, Spielstände und Storywege offline nutzbar halten.

Die Vorschläge sind noch nicht zugesagt. Wähle pro Arbeitsgang eine zusammenhängende Änderung, beschreibe den Test und aktualisiere die Checkliste.

## Version und Deployment

1. Pro neuer Änderung in PowerShell 7 einmal `./version.ps1 minor -Title "Titel" -Notes "Änderung für Spieler"` ausführen. Für Fehlerkorrekturen `patch`, für inkompatible Änderungen `major` wählen. Dann `./version.ps1 check` und `git diff --check`.
2. Jedes fertig getestete Update gemäß dauerhaftem Auftrag vom 29.12.2026 direkt über den Pi auf GitHub veröffentlichen, sofern der Nutzer nichts anderes vorgibt. Geprüfte Dateien inklusive neuer Module und Versionsnotizen committen. `git push origin dev`, dann `$tag = 'v' + (cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version`, `git tag $tag` und `git push origin "refs/tags/$tag"`. Nur bei Erfolg fortfahren. Bestehende Tags nie verschieben.
3. `gh run list -w release.yml`, danach `gh run watch RUN_ID --exit-status`. Windows baut und testet. Der Pi startet bei Bedarf, prüft die Pakete und veröffentlicht sie. Offline im Leerlauf ist normal.
4. Bei Fehlern `gh run view RUN_ID --log-failed` und vorhandene Entwürfe prüfen. Zum Abschluss Setup öffentlich herunterladen, SHA-256 vergleichen und Downloadlink melden. Diese Liste aktualisieren.
