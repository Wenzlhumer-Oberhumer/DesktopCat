// Offline Windows integration test. Requires Playwright, Edge, Python 3 and an
// existing React 18.3.1 cache. Run: node tests/react-form.cjs <path/to/node_modules>
"use strict";
const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const { randomUUID } = require("node:crypto");
const { once } = require("node:events");
const fs = require("node:fs");
const path = require("node:path");

const read = file => fs.readFileSync(file, "utf8");
const src = path.resolve(__dirname, "../src/tool_runtime");
const modules = path.resolve(process.argv[2]);
const assets = {
  "/app.js": read(path.join(src, "app.js")),
  "/react.js": read(path.join(modules, "react/umd/react.production.min.js")),
  "/react-dom.js": read(path.join(modules, "react-dom/umd/react-dom.production.min.js")),
};

async function check(browser, lang) {
  const de = lang === "de";
  const key = randomUUID();
  const html = read(path.join(src, "index.html")).replace('lang="de"', 'lang="' + lang + '"');
  const context = await browser.newContext({locale: de ? "de-DE" : "en-US", viewport: {width: 390, height: 720}});
  const server = spawn("python", ["-I", "-S", "-B", "-u", "-X", "utf8", path.join(src, "server.py")],
    { windowsHide: true, stdio: ["pipe", "pipe", "inherit"] });
  const exited = once(server, "exit");
  const stop = async () => {
    if (!server.killed && server.exitCode === null) server.kill();
    await exited;
  };
  try {
    server.stdin.end(JSON.stringify({
      key, pages: {"/": html, ...assets},
      source: "def handle(data): return {'sum': sum(data['items'])}",
    }));
    const port = await Promise.race([
      once(server.stdout, "data", {signal: AbortSignal.timeout(8000)}).then(([chunk]) => Number(chunk)),
      exited.then(() => { throw Error("Test server exited before announcing port"); }),
    ]);
    assert(Number.isInteger(port) && port > 0 && port < 65536);
    const origin = "http://127.0.0.1:" + port;
    const page = await context.newPage();
    page.setDefaultTimeout(7500);
    let posts = 0;
    const failures = [];
    page.on("pageerror", e => failures.push(e.message));
    await context.route("**/*", route => {
      const url = new URL(route.request().url());
      if (url.origin !== origin) {
        failures.push("Non-local request");
        return route.abort();
      }
      if (url.pathname === "/api") posts++;
      return route.continue();
    });
    await page.goto(origin + "/#" + key);
    const input = page.getByRole("textbox");
    const run = page.getByRole("button", {name: de ? "Ausführen" : "Run", exact: true});
    const problem = page.getByRole("alert");
    const output = page.locator("pre");
    const hint = de ? "Gib ein JSON-Objekt" : "Enter a JSON object";
    await input.waitFor();
    assert.equal(await page.evaluate(() => React.version), "18.3.1");
    for (const bad of ["[]", "null", "42", '{"items": [3],\n}']) {
      await input.fill(bad);
      await run.click();
      const message = bad.startsWith("{") ? (de ? "Zeile 2, Spalte 1" : "line 2, column 1") : hint;
      await problem.filter({hasText: message}).waitFor();
      assert.equal(await input.getAttribute("aria-invalid"), "true");
      const at = bad.startsWith("{") ? bad.length - 1 : 0;
      assert.deepEqual(await input.evaluate(el => [el.selectionStart, el.selectionEnd]), [at, at + 1]);
      assert.equal(posts, 0);
    }
    // Even an unexpected HTTP 400 must not leak the API's English error.
    await page.route(origin + "/api", route => route.continue({postData: "[]"}), {times: 1});
    await input.fill('{"items":[3,4,5]}');
    await run.click();
    await problem.filter({hasText: hint}).waitFor();
    await run.click();
    await output.filter({hasText: '"sum": 12'}).waitFor();
    assert.equal(await problem.textContent(), "");
    await stop();
    const refused = page.waitForEvent("requestfailed", r => r.url() === origin + "/api");
    await run.click();
    assert.match((await refused).failure().errorText, /ERR_CONNECTION_REFUSED/);
    await output.filter({hasText: de ? "Im Browser öffnen" : "Open in browser"}).waitFor();
    assert.match(await output.textContent(), de ? /erneut.*neuen Tab/ : /Restart.*new tab/);
    assert.doesNotMatch(await page.locator("body").innerText(), /Failed to fetch|JSON object required/);
    assert.equal(await run.isEnabled(), true);
    assert.deepEqual(failures, []);
    console.log(lang, "PASS: local validation, selection, HTTP 400, valid result, stopped server");
  } finally {
    await stop();
    await context.close();
  }
}

(async () => {
  const browser = await chromium.launch({channel: "msedge", headless: true,
    args: ["--disable-background-networking", "--no-first-run", "--no-default-browser-check"]});
  try {
    console.log("Edge", browser.version());
    for (const lang of ["de", "en"]) await check(browser, lang);
  } finally {
    await browser.close();
  }
})().catch(err => { console.error(err.message); process.exitCode = 1; });
