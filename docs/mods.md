# Mods für Desktop Cat / Mods for Desktop Cat

*English below.*

Eine Mod bringt Möbel, Tiere und Geschichten mit. Sie besteht nur aus einer Textdatei und Bildern. Ein Programm kann nicht darin stecken: Desktop Cat führt nichts aus einer Mod aus.

Mods laufen in Desktop Cat für Windows ab 8.3.0.

## Schnellstart

1. **Einstellungen → Allgemein & Pflege → Mods → „Beispiel & Anleitung anlegen“**. Danach liegt `teestunde` im Mod-Ordner.
2. **„Neu starten und laden“**. Der Teewagen steht jetzt im Laden bei den Möbeln, die Tiere im Tier-Editor unter „Aus Mods“ und die Geschichte in der Post.
3. Kopiere den Ordner, gib ihm einen neuen Namen und ändere, was du magst. Nach jedem Neustart steht unter „Mods“, ob alles passt, sonst mit dem Grund.

## Aufbau

```
mods/
  meine-mod/
    mod.json
    lampe.png
```

Ordnernamen und jede `id` bestehen aus `a–z`, `0–9`, `_` und `-`, höchstens 40 Zeichen. Ändere eine `id` nicht mehr, sobald jemand die Mod benutzt, denn daran hängt der Spielstand.

Texte haben zwei Sprachen: `{ "de": "Teewagen", "en": "Tea trolley" }`. Deutsch ist Pflicht. Fehlt Englisch, erscheint der deutsche Text.

```json
{
  "format": 1,
  "name": { "de": "Meine Mod", "en": "My mod" },
  "author": "Dein Name",
  "about": { "de": "Worum es geht." },
  "furniture": [],
  "animals": [],
  "story": [],
  "puzzles": []
}
```

`format` und `name` sind Pflicht. Unbekannte Felder in `mod.json` werden abgelehnt, damit Tippfehler auffallen.

### Möbel

```json
{ "id": "lampe", "name": { "de": "Pilzlampe" }, "price": 30, "image": "lampe.png" }
```

- `price`: 1 bis 999.
- `image`: PNG, höchstens 1024 × 1024 Pixel und 2 MB, durchsichtiger Hintergrund. Auf dem Desktop ist ein Möbelstück 96 × 120 Pixel groß, mit dem Boden knapp über der Unterkante. 384 × 480 Pixel passen gut.

### Tiere

```json
{ "name": { "de": "Matcha" }, "code": "DCAT2:…" }
```

Den Code kopierst du im Tier-Editor.

### Geschichten

Jedes Kapitel hat `id`, `title` und `steps`. Kapitel öffnen sich der Reihe nach. `unlock` stellt zusätzlich eine Bedingung.

| Schritt (`t`) | Was passiert | Felder |
|---|---|---|
| `dir` | Erzähltext | `de`, `en` |
| `say` | jemand spricht | `who`, `name`, `de`, `en` |
| `note` | Zettel oder Brief | `de`, `en` |
| `choice` | Auswahl | `key`, `prompt`, `opts` mit `v`, `de`, `en` und `reply` |
| `action` | Knopf zum Weitermachen | `id`, `de`, `en`, `done` |
| `puzzle` | Rätsel | `id` |
| `set` / `inc` | merken / hochzählen | `key`, bei `set` auch `v` |

`when` zeigt einen Schritt nur unter einer Bedingung: `sorte=kakao`, `tassen>=2`, `!solved:loeffel`, `done:besuch & night`. Möglich sind die eigenen Schlüssel der Mod sowie `lang` und `night`.

### Rätsel

Drei Arten: `pick` (auswählen), `order` (sortieren), `text` (Wort eingeben). `solution` ist Pflicht, damit niemand stecken bleibt. `easy` (leichte Fassung) und `hints` (höchstens 6) sind freiwillig.

```json
"hard": { "q": { "de": "Was klappert?" }, "kind": "pick",
          "data": { "opts": [ { "de": "Tasse" }, { "de": "Mond" } ], "answer": [0] } }
"hard": { "q": { "de": "Der Reihe nach" }, "kind": "order",
          "data": { "items": [ { "de": "Wasser" }, { "de": "Tee" } ], "answers": [[0, 1]] } }
"hard": { "q": { "de": "Welches Wort?" }, "kind": "text",
          "data": { "shown": { "de": "TSAG" }, "answers": ["GAST"], "answers_en": ["GUEST"] } }
```

## Grenzen

- Höchstens 50 Mods, je Mod 60 Möbel, 60 Tiere, 60 Kapitel und 60 Rätsel; `mod.json` bis 512 KB.
- Mods zahlen keine Belohnungen, lösen keine Spielereignisse aus und lesen nichts aus deiner Geschichte.
- Kylie selbst lässt sich nicht verändern.
- Ist etwas nicht in Ordnung, bleibt die ganze Mod draußen. Das Spiel läuft weiter.
- Nimmst du eine Mod heraus, bleibt dein Spielstand heil. Legst du sie zurück, geht es dort weiter.
- Beim Umzug auf einen anderen PC reisen Mods in der Spielstand-Datei mit.

---

## English

A mod adds furniture, animals and stories. It is one text file plus pictures. It can't contain a program: Desktop Cat never runs anything from a mod. Mods work in Desktop Cat for Windows from 8.3.0.

**Quick start:** Settings → General & Care → Mods → “Add example & guide”, then “Restart and load”. Copy the folder `teestunde`, rename it and change what you like. After a restart, the Mods card says whether it loaded, or why not.

**Layout:** `mods/<name>/mod.json` plus PNG files. Folder names and ids use `a–z`, `0–9`, `_`, `-`, up to 40 characters. Texts are `{ "de": "…", "en": "…" }`; German is required and is shown when English is missing. `format` (1) and `name` are required, unknown fields in `mod.json` are refused.

**Furniture:** `id`, `name`, `price` (1–999), `image` (PNG up to 1024 × 1024 and 2 MB, transparent). A piece is 96 × 120 pixels on the desktop; 384 × 480 works well.

**Animals:** `name` and the `code` you copy from the animal editor.

**Stories:** chapters with `id`, `title`, `steps` and an optional extra `unlock` condition; chapters open in order. Step types are in the table above. `when` shows a step only under a condition such as `sorte=kakao`, `tassen>=2`, `!solved:loeffel` or `done:besuch & night`. Conditions can use the mod’s own keys plus `lang` and `night`.

**Puzzles:** `pick`, `order` or `text`, as in the samples above. `solution` is required so nobody gets stuck; `easy` and up to 6 `hints` are optional.

**Limits:** 50 mods; 60 pieces, animals, chapters and puzzles each; `mod.json` up to 512 KB. Mods can't pay rewards, trigger game events or read your story, and Kylie herself can't be changed. A mod with a mistake stays out as a whole and the game goes on.
