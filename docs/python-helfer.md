# Python-Helfer in DesktopCat

## Ein Werkzeug erstellen

1. Im Chat den Python-Helfer öffnen und die Aufgabe beschreiben. Für ein normales Skript eignet sich etwa „Zeige einen kleinen Countdown mit Start und Pause in einem Fenster“. Die lokale KI muss in den Einstellungen aktiviert sein.
2. Für eine Browseroberfläche „React-Oberfläche im Browser“ wählen. Zum Ausprobieren passt „Lies die Liste zahlen aus der Eingabe und gib ihre Summe zurück“. Das feste Formular nimmt ein JSON-Objekt wie `{"zahlen":[3,4,5]}` an. Die Python-Funktion `handle(data: dict) -> dict` liefert das Ergebnis.
3. „Code erstellen“ legt ein neues Projekt unter `%APPDATA%\Mochi\python-tools\tool-0001` an. Die Nummer steigt mit jedem Projekt. Bei abweichendem Datenordner steht der tatsächliche Pfad im Helfer. „Ordner öffnen“ und „Kopieren“ stehen bereits vor der Installation zur Verfügung.
4. Falls die Laufzeit fehlt, zuerst „Installation prüfen“ lesen. „Jetzt installieren“ erlaubt die fehlenden Downloads. DesktopCat verwendet [WinGet](https://learn.microsoft.com/windows/package-manager/winget/install) mit der Quelle `winget` und festen Paketkennungen. Dabei werden die Quellen- und Paketbedingungen akzeptiert. Windows kann eine zusätzliche Bestätigung verlangen. Bei fehlendem WinGet zuerst den Microsoft App-Installer einrichten.
5. Vor jedem Start den vollständigen Inhalt von `main.py` prüfen. „Start prüfen“ und danach „Einmal ausführen“ startet das Projekt mit den Rechten des angemeldeten Benutzers. Bei einem React-Projekt anschließend „Im Browser öffnen“ wählen. Das Formular schickt die Eingabe erst bei „Ausführen“ an die Funktion. „Stopp“ im Helfer beendet den laufenden Prozess.

## Projekt erneut öffnen

Wähle im Python-Helfer **Gespeicherte Projekte** und anschließend etwa **tool-0001 · Python**. Die neueren Projekte stehen oben. **Aktualisieren** liest die Liste erneut ein. Die lokale KI darf dabei ausgeschaltet sein. Vor dem Wechsel musst du ein laufendes Werkzeug stoppen. Beim Öffnen siehst du den aktuellen Code und musst den Start erneut freigeben.

## Laufzeit und Grenzen

- Für Python genügen Python 3 ab 3.9 und die Standardbibliothek. Fehlt Python, ist `Python.Python.3.13` das Installationsziel. Terminaleingaben werden nicht unterstützt. Textausgaben erscheinen nach dem Ende des Prozesses und sind auf 32 KiB begrenzt.
- Beim erstmaligen Einrichten der Browseroberfläche wird nötigenfalls `OpenJS.NodeJS.LTS` installiert. npm lädt React und React DOM in Version 18.3.1 aus der npm-Registry in den eigenen Datenordner unter `runtime\react-18.3.1`. Das Einrichten nutzt [npm mit deaktivierten Paketskripten](https://docs.npmjs.com/cli/v11/commands/npm-install/#ignore-scripts). Beim nächsten Start verwendet der Helfer die lokalen Dateien.
- Die feste Browseroberfläche nutzt eine lokale Adresse auf `127.0.0.1` mit wechselndem Port. Der Teil der Adresse nach dem Doppelkreuz enthält einen Sitzungsschlüssel. Die Adresse nicht weitergeben. Eingaben an `POST /api` sind auf 65.536 Bytes begrenzt. Nach „Stopp“ ist die Seite im alten Tab nicht mehr verbunden.
- **Das Werkzeug läuft mit Benutzerrechten.** Der [isolierte Python-Start](https://docs.python.org/3/using/cmdline.html#cmdoption-I) begrenzt den Importsuchpfad. Der ausgeführte Code kann trotzdem Dateien lesen, ändern und Netzwerkverbindungen aufbauen. Bei unklaren Berechtigungen den Start abbrechen. Wenn Projektdateien nach der Vorschau geändert wurden, verweigert DesktopCat die Ausführung. Ein neues Projekt lässt sich über „Code erstellen“ anlegen.

## Lokale Prüfung

`cargo test --release --offline --locked --lib tool_runtime::tests` prüft die Dateifreigabe und die Installationssperre im Testbetrieb. Mit vorhandenem Python prüft `cargo test --release --offline --locked --lib local_python_output_and_react_api -- --ignored` zusätzlich eine feste Testfunktion auf der lokalen Schnittstelle. Dafür genügen Platzhalter für die React-Bibliotheken. Eine Installation, echte Browserdarstellung oder Ausführung einer KI-Antwort findet in diesen Tests nicht statt.
