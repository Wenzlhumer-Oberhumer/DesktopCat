# Desktop Cat 8.4.0 · Stand der Abnahme

Die Nummern verweisen auf die 100 Beobachtungen aus der lokalen Grafik- und Spielkritik zu 8.3.1. Die Gruppen zeigen, was sich geändert hat und welche Teile noch eine Prüfung oder weitere Arbeit brauchen.

| Punkte | Änderungen | Noch prüfen oder ausbauen |
|---|---|---|
| 1–10 | Originalbilder für Kylie im Browser und im Android-Overlay, feste Proportionen, unterschiedliche Silhouetten, Bodenkontakt, Schnee und Ruhephasen | Android auf einem echten Gerät mit Drehung und Bildschirmrändern prüfen |
| 11–20 | Dorfansicht, Hausformen, Licht, Markierungen, Weg und Begegnungen überarbeitet. Im Album bleibt nach dem Tee die Tasse sichtbar. | Die Tasse ist bislang ein Albumstück. Platzierung von Möbeln auf mehreren realen Monitoren prüfen. |
| 21–32 | Webpflege pro Tier, verständlichere Sättigung, Antworten auf Ortswünsche und Geschichten, kompakte Navigation, Wettervorschau und Notizen | Browserdialoge bleiben lokal vorgegebene Antworten. Desktop-Spielstände werden nicht mit dem Browser synchronisiert. |
| 33–44 | Persönliche Rückkehr, Hinweise von Kylie, Briefnachträge je nach Entscheidung, Übergang zur zweiten Geschichte und Teeszene | Die Nachträge gelten für einzelne Szenen. Eine allgemeine Konfliktsimulation und eine globale Pause für alle Benachrichtigungen fehlen. |
| 45–52 | Futterregeln und Bankreserve, Kaufvorschau, offene und realisierte Anlageergebnisse, Berufserinnerungen und kostenlose Notrationen | Langzeitbalance mit mehreren Tieren über mehrere Spielwochen beobachten |
| 53–58 | Funktionsübersicht, Tagesbrief, Spielwelt unter Unix, bewusste Freigabe für Desktopänderungen und reduzierter Export | Linux und macOS nativ nachspielen. Die Weltkopie enthält weiter Tiernamen und ist keine anonyme Datei. |
| 59–63 | Modellauswahl nach Nutzungswunsch, Bildvorschau, Herkunft von Erinnerungen, Projektvergleich, Web-Speicherfehler | Mit lokalem Bildmodell und unterschiedlichen Grafikkarten messen |
| 64–66 | Testauftrag in WEITER.md auf aktuelle Setup-Dateien umgestellt | Akkumessungen, Netzwerkabbruch, fehlerhafte Prüfsumme und erste zehn Minuten auf allen Geräten bleiben offen. |
| 67–82 | Kürzerer Einstieg mit Ei, altersabhängige Darstellung, kompaktere Navigation und Poststatus | Einstieg und Wiederfinden des Briefkastens mit neuen Spielern beobachten |
| 83–90 | Erzählende Stationsnamen, Porträts, Kontrast, Pausen und die Reaktion beim Tee | Leserhythmus mit und ohne reduzierte Bewegung vergleichen |
| 91–100 | Kurze echte Fragen zählen, Freundschaft, Tierübersicht, Chat, Lernen, große Schrift und Saisonwahl überarbeitet | Bedienung mit Tastatur und Screenreader auf realen Geräten nachprüfen |

## Lokale Ergebnisse vom 29. Dezember 2026

- Versionsprüfung und `git diff --check` bestanden. Im ersten Release-Testlauf erwarteten vier Tests alte Texte. Nach Korrektur der Erwartungen bestanden im Standardprofil 393 Bibliotheks- und drei Integrationstests. Der Release-Testlauf wurde danach nicht wiederholt.
- Zwei der zwölf optionalen Tests liefen zusätzlich erfolgreich. Der Bildtest renderte 31 Dialogansichten. Gemma 4 E4B erreichte mit der separaten llama.cpp-Testlaufzeit b13774 auf der GPU 16,1 Token pro Sekunde und beantwortete Story- und Chat-Anfragen. Der Bildfreigabetest verwendete ein synthetisches JPEG.
- Edge prüfte fünf Fenstergrößen, acht Silhouetten, Offline-Start und Datenübernahme beim Cachewechsel. Android wurde lokal nicht gebaut.
- Beide Windows-Programme wurden im Releaseprofil gebaut. Das isolierte Setup mit den lokalen 8.2.0-Binärdateien und aktuellen Installationsregeln bestand Upgrade, Dateivergleich, Start beider Varianten, Sperrtests und Deinstallation. Der Starttest fand 101 Szenen, 41 Rätsel, 17 Briefe, 20 Geheimnisse und 19 Rollen.
- SHA-256 für das lokale `DesktopCat-Setup-8.4.0.exe` ist `F503DC7EE4950CEF21487280C17D10A168E30FD1B713377FD49BE17038ACFD06`.

## Öffentliche Pakete

Der [Release-Lauf](https://github.com/Wenzlhumer-Oberhumer/DesktopCat/actions/runs/52492488353) hat alle vier Pakete gebaut und über den Pi veröffentlicht. Die folgenden Werte wurden nach dem öffentlichen Download mit GitHub und den jeweiligen Prüfsummendateien abgeglichen. Der lokale Test-Build hat eine eigene Prüfsumme.

| Paket | SHA-256 des veröffentlichten Downloads |
|---|---|
| Windows | `42bb4694a708ed23ef9c0f4c91c4b71530476acbdd9e5777438878838bb41928` |
| Android | `ef845425990f7f94258537b4df08da763225ff6abb9230c78c53deaca65a5ddc` |
| Linux | `d8dcc5300ea1998402ca1176d75961e8e83b04a5b35a115cfacbe1452663420d` |
| macOS | `f3734dba49ada6e0a1146d1f13e92c4b664c343130e9a41c373f2c8452f184a6` |

## Weitere Geräteprüfungen

1. Mit einem separaten Profil ein Ei wecken, eine Pflegeaktion ausprobieren, eine Option ändern, schließen und den Fortschritt nach dem Neustart kontrollieren.
2. Unter Windows eine Bildvorschau abbrechen, eine zweite freigeben und mit einem lokalen Modell die Antwort kontrollieren. Für den Test nur unkritische Fenster verwenden.
3. Die Weltkopie auf einem zweiten Testprofil importieren. Vor einem echten Umzug zusätzlich den vollständigen Spielstand sichern.
4. Unter Android die Overlay-Berechtigung entziehen und neu erteilen, anschließend Rotation und langen Druck prüfen.
