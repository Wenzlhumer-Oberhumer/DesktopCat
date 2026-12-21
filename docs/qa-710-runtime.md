# DesktopCat 7.1.0 – React und lokale Python-API

Am 21.12.2026 auf Windows mit leerem DesktopCat-Profil unter `target/qa710-runtime` geprüft. Ein separater Rust-Testtreiber nutzte `src/tool_runtime.rs` direkt, ein festes Python-Beispiel summierte Zahlen. Der Browser lief ohne sichtbares Fenster.

| Prüfung | Beobachtung |
|---|---|
| Ersteinrichtung | `probe(true)` meldete fehlendes React. Nach Freigabe des npm-Netzzugriffs installierte `install(true)` fünf Pakete im Profil, darunter React und React DOM 18.3.1. Verwendet wurden Python 3.13.18, lokales Node.js 26.13.1 und npm 11.20.0. |
| Wiederanlauf | Neue Prozesse öffneten dasselbe Projekt mit gespeicherten Bibliotheken. Edge 159.0.4402.72 zeigte die deutsche und englische React-Seite. Alle Seitenanfragen blieben auf der lokalen Adresse. |
| Eingabe | „Ausführen“ und „Run“ lieferten für `{"zahlen":[3,4,5]}` die Summe 12 und für `{"zahlen":[-1,2.25]}` die Summe 1,25. Die API lehnte `[]` mit HTTP 400 ab. Auch in der deutschen Oberfläche erschien die englische Meldung „JSON object required“. |
| Zugriff | Ohne Sitzungsschlüssel kam HTTP 403, für `/main.py` HTTP 404. |
| Stopp | Nachdem Rust das Werkzeug beendet hatte, versuchte der alte Tab beim erneuten Klick eine Anfrage. Edge meldete `ERR_CONNECTION_REFUSED`, die Oberfläche zeigte „Failed to fetch“. Auch ein zweiter Verbindungsversuch scheiterte. |

Eine unvollständige Python-Testkopie löste beim Vorversuch einen Windows-Dialog wegen fehlender `zlib.dll` aus. Für die API wurde die vorhandene Python-Installation mit isoliertem Profil verwendet. Es gab keine Systeminstallation.

**Offen** bleiben der WinGet-Durchlauf auf frischem Windows ohne Python, Node.js und npm, die Installationsentscheidung im Chat einschließlich Ablehnen und erneutem Anfordern sowie ein vollständiger Windows-Neustart ohne Netzwerk. Auf dem Testgerät war keine nutzbare Windows-Sandbox oder isolierte VM verfügbar. Die Prüfung deckte die Laufzeit und Browserseite ab. Der DesktopCat-Dialog wurde dabei nicht bedient.
