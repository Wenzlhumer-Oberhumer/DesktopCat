# Desktop Cat 8.5.0 · Lokale Prüfung

Am 29. Dezember 2026 bestanden 401 Bibliotheks- und drei Integrationstests. Von 13 optionalen Tests liefen der CPU-Vergleich und die gerenderten Dialogansichten separat erfolgreich. Das isolierte Upgrade mit lokal gebauten 8.4.0-Programmen bestand Dateivergleich, Sperrtests, Start beider Programmvarianten und Deinstallation. SHA-256 des lokalen Windows-Setups ist `CB171C0B8ED482BA77E471D9E8FCFBA4242817495EBF5963CCA2007575E0A97B`.

## Vergleich auf der CPU

Windows, 20 logische Prozessoren, 31,8 GiB RAM. Alle vier Läufe meldeten `RunningCpu`. Die GPU war für die Modellberechnung ausgeschaltet. Die Werte stammen aus einem einzelnen Vergleich mit llama.cpp b13774 und 2048 Kontextplätzen. Sie sind keine Prognose für einen Laptop mit 4 GB RAM.

| Modell | GGUF in MB | Spitze in GiB | Token/s | Erste sichtbare Antwort |
|---|---:|---:|---:|---:|
| [Qwen3 0.6B](https://huggingface.co/unsloth/Qwen3-0.6B-GGUF) | 397 | 0,95 | 50,0 | 176–569 ms |
| [LFM2.5 1.2B](https://huggingface.co/LiquidAI/LFM2.5-1.2B-Instruct-GGUF) | 731 | 1,28 | 48,3 | 131–135 ms |
| [Qwen3 1.7B](https://huggingface.co/unsloth/Qwen3-1.7B-GGUF) | 1107 | 2,05 | 30,5 | 509–1061 ms |
| [Gemma 3 1B](https://huggingface.co/unsloth/gemma-3-1b-it-GGUF) | 806 | 1,00 | 38,8 | 242–287 ms |

Die Spitze ist der höchste beobachtete Windows-Arbeitssatz des Serverprozesses. Spiel und Betriebssystem brauchen zusätzlich Speicher. Die Textgeschwindigkeit stammt aus der standardisierten Zählaufgabe. Die Zeiten messen vier kurze deutsche Fragen bei bereits geladenem Modell. Bei beiden Qwen3-Modellen zeigt der Chat erst die geprüfte komplette Antwort. Bei Gemma und LFM zählt der erste sichtbare Textteil. Die Modelle sind separat herunterladbar, im Setup sind keine Gewichte enthalten. Beide neuen Qwen-Pakete sind laut Anbieter Apache-2.0-lizenziert. Die GGUF-Dateien wurden vor dem Test mit den SHA-256-Angaben der jeweiligen Anbieter verglichen.

## Was im Gespräch auffiel

- **Trösten.** LFM schlug vor, mit Luna einen Schal zu suchen. Gemma bot Nähe an. Die kleinen Qwen-Modelle erfanden teils ungebräuchliche Wörter.
- **Rätsel.** Keines der Modelle lieferte zum frei gestellten Rätsel über Zähne einen verlässlichen Tipp. Der Spielbefehl „Rätseltipp“ verwendet deshalb die geschriebenen Hinweise des aktuell begonnenen Rätsels. Er berücksichtigt bereits gelesene Tipps und öffnet keine zukünftigen Lösungen.
- **Nach Hause.** Die freien Antworten wechselten zwischen Zustimmung und unpassenden Vorschlägen. Die konkrete Einladung mit „Mir ist kalt.“ wird vor dem Modell lokal erkannt. Fragen und verneinte Sätze lösen den Wechsel im Test nicht aus.
- **Python.** LFM und Qwen3 1.7B nannten für `print(2+3)` die richtige Ausgabe. Dieser Vergleich prüft Erklärungen, keine Codeausführung.

## Nachstellen

1. Einen isolierten Testordner für `DESKTOPCAT_DATA_DIR` setzen, `DESKTOPCAT_TEST=1` verwenden. `DESKTOPCAT_QA_MODELS` auf die vier Q4_K_M-Dateien im selben Ordner und `DESKTOPCAT_QA_SERVER` auf die lokale llama-server.exe setzen.
2. `cargo test --locked --offline --lib budget_german_cpu_dialogues -- --ignored --nocapture` vergleicht dieselben Fragen ohne Profildaten. Antworten und Zeiten variieren. Inhalt von Hand beurteilen.
3. `cargo test --locked --offline --lib windows_dialog_screens -- --ignored` rendert 33 Ansichten, darunter die KI-Einstellungen bei 384 × 500 und 840 × 1040 Pixeln.

## Sparmodus

Im separaten Windows-Taktversuch ergaben fünf Sekunden aktives Eco 150 Ticks. Ohne Interaktion waren es 100. Für schlafende Tiere gab es 14 statt 37 Zeichentermine, für ruhende Tiere 25 statt 50. Das ist eine Taktmessung. Für belastbare Aussagen zu Akkulaufzeit und Reaktionszeit fehlen reale Geräte mit 4 und 8 GB RAM sowie Verbrauchsmessungen.
