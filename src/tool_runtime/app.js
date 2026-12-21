"use strict";
const h = React.createElement;
const de = document.documentElement.lang === "de";
const key = location.hash.slice(1);
function Tool() {
  const [input, edit] = React.useState("{}");
  const [output, display] = React.useState("");
  const [busy, wait] = React.useState(false);
  async function send() {
    wait(true);
    try {
      const body = JSON.stringify(JSON.parse(input));
      const result = await fetch("/api", {
        method: "POST",
        headers: {"Content-Type": "application/json", "X-DesktopCat": key},
        body
      });
      display(JSON.stringify(await result.json(), null, 2));
    } catch (error) {
      display(error.message);
    } finally {
      wait(false);
    }
  }
  return h(React.Fragment, null,
    h("small", null, "DesktopCat  /  React + Python  /  127.0.0.1"),
    h("h1", null, de ? "Dein Werkzeug" : "Your tool"),
    h("label", null, de ? "Eingabe als JSON-Objekt" : "JSON object input",
      h("textarea", {value: input, spellCheck: false, onChange: e => edit(e.target.value)})),
    h("button", {type: "button", onClick: send, disabled: busy}, busy ? "…" : de ? "Ausführen" : "Run"),
    h("h2", null, de ? "Ergebnis" : "Result"),
    h("pre", {"aria-live": "polite"}, output || "—")
  );
}
ReactDOM.createRoot(document.getElementById("root")).render(h(Tool));
