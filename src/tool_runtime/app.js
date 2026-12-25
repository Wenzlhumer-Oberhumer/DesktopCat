"use strict";
const h = React.createElement;
const de = document.documentElement.lang === "de";
const key = location.hash.slice(1);
function Tool() {
  const [input, edit] = React.useState("{}");
  const [output, display] = React.useState("");
  const [busy, wait] = React.useState(false);
  const [problem, warn] = React.useState("");
  const field = React.useRef(null);
  const objectHint = de
    ? 'Gib ein JSON-Objekt mit geschweiften Klammern ein, zum Beispiel {"zahl": 2}.'
    : 'Enter a JSON object in braces, for example {"number": 2}.';
  function invalid(message, at) {
    display("");
    warn(message);
    field.current.focus();
    field.current.setSelectionRange(at, at + 1);
  }
  async function send() {
    let data;
    try {
      data = JSON.parse(input);
    } catch (error) {
      const offset = error.message.match(/position (\d+)/)?.[1];
      const at = Number(offset ?? input.length);
      const lines = input.slice(0, at).split("\n");
      const line = lines.length, column = lines.at(-1).length + 1;
      return invalid(de
        ? `Ungültiges JSON in Zeile ${line}, Spalte ${column}. Prüfe Klammern, Kommas und Anführungszeichen.`
        : `Invalid JSON at line ${line}, column ${column}. Check brackets, commas and quotation marks.`,
        Math.max(0, Math.min(at, input.length - 1)));
    }
    if (!data || typeof data !== "object" || Array.isArray(data)) {
      return invalid(objectHint, input.search(/\S/));
    }
    if (new TextEncoder().encode(input).length > 65536) {
      return invalid(de ? "Kürze die Eingabe auf höchstens 64 KiB." : "Shorten the input to at most 64 KiB.", 0);
    }
    warn("");
    wait(true);
    try {
      const result = await fetch("/api", {
        method: "POST",
        headers: {"Content-Type": "application/json", "X-DesktopCat": key},
        body: input
      });
      if (result.status === 400) return invalid(objectHint, 0);
      if (result.status === 403) throw new Error();
      display(JSON.stringify(await result.json(), null, 2));
    } catch {
      display(de
        ? "Werkzeug nicht erreichbar. Starte es im Python-Helfer erneut und wähle „Im Browser öffnen“. Verwende den neuen Tab."
        : "Tool unavailable. Restart it in Python helper and choose “Open in browser”. Use the new tab.");
    } finally {
      wait(false);
    }
  }
  return h(React.Fragment, null,
    h("small", null, "DesktopCat  /  React + Python  /  127.0.0.1"),
    h("h1", null, de ? "Dein Werkzeug" : "Your tool"),
    h("label", null, de ? "Eingabe als JSON-Objekt" : "JSON object input",
      h("textarea", {value: input, ref: field, spellCheck: false, readOnly: busy,
        "aria-invalid": !!problem, "aria-describedby": "problem",
        style: problem ? {border: "2px solid #aa391d"} : undefined,
        onChange: e => { edit(e.target.value); warn(""); }})),
    h("div", {id: "problem", role: "alert", style: {color: "#983118"}}, problem),
    h("button", {type: "button", onClick: send, disabled: busy}, busy ? "…" : de ? "Ausführen" : "Run"),
    h("h2", null, de ? "Ergebnis" : "Result"),
    h("pre", {"aria-live": "polite"}, output || "—")
  );
}
ReactDOM.createRoot(document.getElementById("root")).render(h(Tool));
