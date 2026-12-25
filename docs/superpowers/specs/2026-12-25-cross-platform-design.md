# Desktop Cat für Windows, macOS und Linux

Stand: 2026-12-25 · Basis: `03fcac3` (v8.1.0) · Status: **Freigegeben am 2026-12-25. Es wurde noch nichts gebaut.**

## 1. Ziel

Desktop Cat soll sich neben Windows auch für macOS und Linux bauen, als GitHub-Release laden und mit einem kurzen Skript einrichten lassen. Alles läuft lokal auf dem PC, auf dem es installiert ist: kein Server, kein Konto.

**Ziele**

- Ein Befehl im Terminal lädt den neuesten Release, prüft ihn und richtet die App ohne Adminrechte ein.
- Kylie, ihre Welt, die Geschichte und die Saison-Welt laufen als Vorschau auf Linux und macOS.
- Windows bleibt so stabil wie heute.

**Nicht-Ziele der ersten Mac- und Linux-Version**

- lokale KI, Python-Helfer, Sprachausgabe, globale Hotkeys
- Hintergrundbild- und Farbthemen
- automatische Updates in der App
- Streiche, die den Mauszeiger bewegen
- GPU-Darstellung, eigenes Wayland-Backend, Intel-Macs, Linux auf ARM, App-Stores und Paketquellen

**Das wäre ein Fehlschlag, auch wenn es technisch läuft**

- Klicks neben der Katze landen nicht im Programm darunter.
- Ein Fehler im Mac- oder Linux-Build verhindert einen Windows-Release.
- Ein Skript installiert eine ungeprüfte Datei, beendet die laufende App ungefragt oder löscht Spielstände.

## 2. Entscheidungen

| Thema | Entscheidung | Von |
|---|---|---|
| Fenster-Schicht | Eigenes Backend pro System, lokal in der App | Besitzer |
| Umfang, Vorschau-Status, X11 für Linux, Umfang der Skripte | Vorschläge vom 25.12. übernommen | Besitzer |
| Geräte | Apple Silicon und Linux x64, Ubuntu als Referenz | Vorschlag, übernommen |
| Mac-Signatur | Nur Ad-hoc-Signatur, kein Apple-Developer-Account | Annahme, bis es einen Account gibt |
| Programme | Mac und Linux bekommen nur „Cat + Seasons“. Der Modus *Nur Saison-Welt* steckt dort schon drin. | Vorschlag dieses Dokuments |
| Updates auf Mac und Linux | Skript erneut ausführen | Vorschlag dieses Dokuments |

## 3. Ansätze

| | A: Eigene Backends (**gewählt**) | B: Alles über winit | C: Vollbild-Overlay pro Monitor |
|---|---|---|---|
| Idee | `LayeredWindow` behält seine Schnittstelle, dahinter liegt je ein Teil für X11 und macOS | Eine Fenster-Bibliothek für Mac und Linux | Alles in einem transparenten Fenster |
| Vorteil | Spielcode und Windows-Fenster bleiben fast unverändert | Weniger doppelter Fenster-Code | Wenige Fenster |
| Nachteil | Zwei Backends zu pflegen | Reihenfolge, globale Maus und fremde Fenster brauchen trotzdem Systemcode | Umbau der über 20 Dateien, viel Software-Rendering |

Für A spricht außerdem, dass `x11rb` und `objc2-app-kit` schon in `Cargo.lock` stehen.

## 4. Etappen

Jede Etappe bekommt einen eigenen Umsetzungsplan und ist für sich nützlich. Die nächste beginnt erst, wenn die vorige abgenommen ist.

### Etappe 1: Windows-Skript

`install.ps1` im Hauptordner, lauffähig in Windows PowerShell 5.1 und PowerShell 7:

```powershell
irm https://raw.githubusercontent.com/Wenzlhumer-Oberhumer/DesktopCat/dev/install.ps1 | iex
```

Ablauf:

1. Neuesten stabilen Release ermitteln.
2. `DesktopCat-Setup-<Version>.exe` und die `.sha256`-Datei in einen neuen Temp-Ordner laden.
3. SHA-256 vergleichen. Bei Abweichung oder fehlender Prüfdatei abbrechen und nichts starten.
4. Läuft Desktop Cat oder die Saison-Welt, freundlich um Beenden bitten und abbrechen. Nichts zwangsweise schließen.
5. Setup still ausführen. Der vorhandene Installer richtet Startmenü, Deinstallation und App ein und startet Kylie danach.
6. Temp-Ordner entfernen, Ergebnis und Version ausgeben.

Der Installer hakt Autostart heute standardmäßig an. Das Skript schaltet diesen Eintrag ab, außer er ist schon vorhanden. So bleibt bei einem Update die frühere Wahl erhalten. Einen eigenen Schalter braucht das Skript nicht: Kylie fragt beim ersten Start selbst nach Autostart. Deinstalliert wird wie bisher über die Windows-Einstellungen.

**Abnahme:** Neuinstallation, Update, falsche Prüfsumme und laufende App jeweils einmal geprüft. Spielstand nach dem Update unverändert.

### Etappe 2: Gemeinsamer Unterbau

Der Code baut und testet auf allen drei Systemen. Noch gibt es keinen Mac- oder Linux-Release.

**Zuerst messen:** `cargo check` auf Ubuntu- und macOS-Runnern liefert die echte Fehlerliste. Bis dahin ist der Aufwand dieser Etappe unbekannt.

- Die `windows`-Abhängigkeit gilt nur noch für Windows.
- `gfx/layered_window.rs` wird aufgeteilt: gemeinsame Typen und je ein Modul pro System mit derselben Schnittstelle. Der Windows-Teil wird nur verschoben, nicht verändert.
- Mac und Linux erhalten zunächst ein leeres Backend, damit Spiel, Geschichte und Zeichnen testbar sind.
- **Schriften:** Heute stehen feste Pfade unter `C:\Windows\Fonts` im Code, ohne Treffer stürzt die App ab. Mac und Linux nutzen mitgelieferte freie Schriften für Text, Emoji und Menüsymbole. Die Menüsymbole liegen in einem privaten Zeichenbereich von Microsofts Schrift und brauchen daher eine Zuordnung. Windows behält seine Schriften. Neue Schriften kommen in `THIRD_PARTY_LICENSES.txt`.
- **Datenordner:** `~/Library/Application Support/Mochi` und `$XDG_DATA_HOME/Mochi`, ersatzweise `~/.local/share/Mochi`. `DESKTOPCAT_DATA_DIR` gilt überall.
- **Nicht unterstützte Funktionen** werden auf Mac und Linux in Menüs und Einstellungen ausgeblendet. Es bleiben keine wirkungslosen Schalter stehen.
- **CI:** Tests auf Windows, Ubuntu und macOS bei jedem Push. Ein Fehler auf jedem der drei Systeme macht die CI rot.

**Abnahme:** `cargo test --locked` läuft auf allen drei Systemen. Der Windows-Build besteht dieselben Tests wie vorher, und Kylie, Menü, Dialoge und Saison-Welt sind einmal am echten Desktop geprüft.

### Etappe 3: Linux-Vorschau

**Zuerst ein Wegwerf-Test:** ein transparentes Fenster und ein Dialog, die unter Ubuntu mit Wayland über XWayland laufen. Er klärt, ob das Fenster frei wandert, über anderen Fenstern bleibt, Klicks daneben durchlässt und sich ziehen lässt. Der Dialog wird ebenfalls auf X11 festgelegt, damit nicht beide Systeme gemischt laufen. Scheitert einer dieser Punkte, stoppen wir und entscheiden neu.

Danach das X11-Backend:

- transparente Fenster mit Klickbereich aus den sichtbaren Pixeln (Shape-Erweiterung)
- Monitore, Arbeitsfläche, Mauszeiger, Tastatur und Reihenfolge der Fenster
- Fensterkanten für den Schnee, soweit X11 sie kennt
- Dialoge, Tray, Ton und Musik, Autostart, Schutz vor Doppelstart
- Ist kein X-Server erreichbar, meldet die App das verständlich und beendet sich.

**Bekannte Grenzen unter Wayland:** kein Schnee auf nativen Wayland-Fenstern. Den Mauszeiger kennt die App eventuell nur, solange er über X11-Fenstern liegt. Ohne Tray-Unterstützung im Desktop bleibt das Rechtsklickmenü der Katze der Zugang zu allem.

**Release-Datei:** `DesktopCat-Linux-x64-<Version>.tar.gz` mit Programm, Symbol und Lizenzen, dazu `.sha256`. Gebaut auf dem ältesten verfügbaren Ubuntu-Runner, damit auch ältere Systeme sie starten können.

**Abnahme:** Automatisch der vorhandene Smoke-Test unter Xvfb. Von Hand in einer Ubuntu-VM: laufen, ziehen, streicheln, Menü, Dialoge, Kylies Welt, eine Story-Szene, Saison-Welt, Ton und Neustart mit erhaltenem Spielstand.

### Etappe 4: macOS-Vorschau

**Zuerst ein Wegwerf-Test auf einem echten Mac:** ein eigenes transparentes Fenster und ein eframe-Dialog aus derselben Hauptschleife. Er klärt, ob beide zusammen flüssig laufen und Klicks richtig ankommen. Scheitert das, entscheiden wir neu. Ohne Mac beginnt diese Etappe nicht.

Danach:

- AppKit-Backend mit randlosen, transparenten Fenstern. Die App schaltet das Durchklicken selbst um, je nachdem, ob die Maus über sichtbaren Pixeln liegt.
- Alle Fenster und Dialoge laufen im Haupt-Thread. Die Zeichen-Threads bleiben und übergeben fertige Bilder.
- eframe wird dafür von 0.31.1 auf eine Version mit `pump_eframe_app` angehoben. Das betrifft auch Windows, deshalb werden dort alle Dialogseiten erneut geprüft.
- Zunächst wird in einfacher Auflösung gezeichnet und auf Retina hochskaliert.
- **Release-Datei:** `DesktopCat-macOS-arm64-<Version>.zip` mit `Desktop Cat.app`, ad hoc signiert, dazu `.sha256`. Beim Download im Browser warnt macOS vor der App. Das steht so in der README.

**Abnahme:** wie Linux, aber auf dem echten Mac.

## 5. Bash-Skript

`install.sh` im Hauptordner entsteht mit Etappe 3 und lernt in Etappe 4 macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/Wenzlhumer-Oberhumer/DesktopCat/dev/install.sh | bash
```

- Erkennt System und Prozessor. Nicht unterstützte Kombinationen enden mit einer klaren Meldung.
- Nimmt den neuesten Release, der eine Datei für dieses System enthält. So bricht nichts, wenn eine Vorschau einmal fehlt.
- Prüft SHA-256 vor dem Entpacken und bricht bei laufender App ab.
- **Linux:** App nach `~/.local/share/desktop-cat`, Befehl `desktop-cat` in `~/.local/bin`, Eintrag im Anwendungsmenü.
- **macOS:** App nach `~/Applications`.
- Tauscht die App erst aus, wenn die neue vollständig entpackt ist.
- `--autostart` schaltet Autostart ein. `--uninstall` entfernt App, Menüeintrag und Autostart, lässt den Spielstand stehen und nennt dessen Ordner.
- Optionen gehen auch beim Einzeiler: `curl -fsSL <Adresse> | bash -s -- --autostart`, ebenso `--uninstall`.
- Braucht kein `sudo` und installiert keine Systempakete.

`.gitattributes` erzwingt für `*.sh` LF-Zeilenenden, sonst wäre das Skript nach einem Commit unter Windows unbrauchbar.

## 6. Release-Ablauf

- Der Windows-Build bleibt Pflicht. Linux- und Mac-Builds laufen im selben Release-Lauf, dürfen aber fehlschlagen.
- Der Raspberry Pi veröffentlicht, sobald Windows erfolgreich ist und die anderen Builds beendet sind.
- Seine Dateiprüfung bleibt streng: Zu jedem erfolgreichen Vorschau-Build werden genau Datei und Prüfsumme erwartet. Von einem fehlgeschlagenen wird nichts angenommen.
- Fehlt eine Vorschau, zeigt der Release-Lauf eine Warnung.
- Windows-Dateinamen und Patches ändern sich nicht. Installierte Versionen suchen nach `DesktopCat-Setup-*.exe`, neue Dateien dürfen nie so beginnen.
- Mac und Linux erhalten keine Patches. Ihre App sucht nicht selbst nach Updates.
- README und Versionsnotizen kennzeichnen Mac und Linux als **Vorschau** und nennen die Grenzen.

## 7. Risiken

| Risiko | Umgang |
|---|---|
| XWayland verhält sich je nach Desktop anders | Wegwerf-Test vor dem Backend, Ubuntu als einzige zugesagte Umgebung |
| Software-Rendering ist bei 4K zu langsam | Bildrate messen, bei Bedarf Bildrate und Partikel senken. GPU erst danach. |
| eframe-Update verändert Windows-Dialoge | Erst in Etappe 4, eigener Commit, alle Seiten prüfen |
| Kein Mac zum Testen | Etappe 4 beginnt erst, wenn einer verfügbar ist |
| Prüfsumme und Datei liegen im selben Release | Schützt vor defekten Downloads, nicht vor einem gekaperten GitHub-Konto. Signaturen wären ein späterer Schritt. |

## 8. Dem Umsetzer überlassen

- interne Aufteilung der Backend-Module
- Auswahl der freien Schriften und die Zuordnung der Menüsymbole
- Bibliotheken für Ton und Tray, möglichst ohne zusätzliche Systempakete
- älteste unterstützte macOS-Version

## 9. Offen, hält Etappe 1 bis 3 nicht auf

- Wer testet auf einem echten Mac?
- Soll es später einen Apple-Developer-Account geben?
