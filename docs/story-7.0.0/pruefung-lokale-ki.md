# Lokaler Dialogtest · 21.12.2026

Für den Test wurde das vorhandene Qwen 3.5 9B Q4_K_M aus LM Studio mit dessen llama.cpp-Laufzeit und CUDA 12 verwendet. Auf dem Testrechner stehen 32 GiB Arbeitsspeicher und eine RTX 3080 mit 10 GiB Grafikspeicher zur Verfügung. Beim ersten Blick waren knapp 6 GiB Grafikspeicher frei. Deshalb wurde der GPU-Lauf gezielt mit 20 ausgelagerten Schichten gestartet. Das ist keine Messung der maximal erreichbaren Geschwindigkeit.

| Lauf | Generierung laut llama.cpp | Start und erste Messung | Chat |
| --- | ---: | ---: | --- |
| GPU, 20 Schichten angefordert | 24,5 Tokens/s | 4,65 s | 10 Textabschnitte |
| CPU, keine GPU-Schichten | 10,6 Tokens/s | 6,79 s | 12 Textabschnitte |

Die Geschwindigkeiten beziehen sich auf den festen Zähltext in `benchmark_model`. Sie liegen in diesen beiden Läufen über bzw. unter der in DesktopCat gesetzten Schwelle von 12 Tokens/s. Einzelmessungen hängen von Auslastung und Dateicache ab. Der Modellvergleich mit Gemma und der Downloadweg waren nicht Teil dieses Tests.

## Beobachtung und Korrektur

Beim ersten Versuch beantwortete das Modell Kylies Satz „Ich hab dich gehört.“ mit dem Beispiel über eine übrig gelassene Hälfte aus ihrer Rollenkarte. Der Test lehnte die mehrzeilige Ausgabe ab. Der [Szenenprompt](../../src/story/mod.rs) enthält jetzt die Stimme der Figur und zum Schluss den konkreten Originalsatz. Die redaktionellen Beispiele bleiben im Buch. Mit demselben Ausgangstext lieferte das Modell danach in beiden Läufen „Ich habe dich gehört, mein Freund.“. Das ist eine Stichprobe. Die geschriebene Zeile bleibt bei jeder Variante sichtbar.

Der Button für Varianten ist auch bei installiertem, ruhendem Modell verfügbar. Ein Klick darf die lokale Laufzeit starten. Bei deaktivierter KI wird keine Anfrage ausgelöst. Die Bereinigung anderer Downloads nimmt ausschließlich Dateien im eigenen Modellordner auf. Ein Test schützt extern verknüpfte Modelle vor versehentlicher Löschung.

## Wiederholung

Der [Integrationstest](../../src/local_llm.rs) heißt `local_llm::tests::local_story_roundtrip`. In einem separaten Testprozess `DESKTOPCAT_DATA_DIR` auf einen neuen temporären Ordner und `DESKTOPCAT_TEST` auf 1 setzen. `DESKTOPCAT_QA_MODEL` bezeichnet eine vorhandene unterstützte GGUF-Datei, `DESKTOPCAT_QA_SERVER` den dazu passenden lokalen llama-server. Dessen Bibliotheken müssen im Prozesspfad verfügbar sein. `DESKTOPCAT_QA_LAYERS` auf 20 bzw. 0 setzen.

```powershell
cargo test --release --lib --locked --offline local_llm::tests::local_story_roundtrip -- --ignored --exact --nocapture
```

Der Test spricht über einen freien Loopback-Port mit dem Server. Er prüft Modellwahl, Antwortzeiten, akzeptierte Storyvariante, Chat-Streaming, Abschalten und Serverstopp mit künstlichen Eingaben. Die Startpfade sind nur für den Testprozess gesetzt. Die Einstellungen des normalen Spiels und von LM Studio bleiben unverändert.
