#!/usr/bin/env node
// The transition harness's driver: headless Chromium over the DevTools protocol
// against the transition page's ?check and ?film modes, a filmstrip (five
// frames) of each transition, a page to read it all on, and report.json.
// Exits 1 if a transition fails a check.
//
//   OUT=<dir> PORT=<port> CHROME=<binary> node transition-driver.js
const { spawn } = require("child_process");
const fs = require("fs");
const path = require("path");

const CHROME = process.env.CHROME || "chromium";
const PORT = process.env.PORT || "8791";
const OUT = process.env.OUT || path.resolve(__dirname, "transition");
const BASE = `http://127.0.0.1:${PORT}/`;
const TRANSITIONS = ["cut", "fade", "dip", "wipe", "iris", "flash"];
// the filmstrip is five 960x540 frames side by side
const FILM = [960 * 5, 540];
const GL = process.env.CHROME_GL ? process.env.CHROME_GL.split(" ")
  : process.platform === "darwin" ? ["--use-angle=metal"]
  : ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

class Cdp {
  constructor(url) {
    this.ws = new WebSocket(url);
    this.id = 0;
    this.pending = new Map();
    this.ws.onmessage = (ev) => {
      const msg = JSON.parse(ev.data);
      if (msg.id && this.pending.has(msg.id)) {
        const { resolve, reject } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        msg.error ? reject(new Error(msg.error.message)) : resolve(msg.result);
      }
    };
    this.ready = new Promise((res, rej) => { this.ws.onopen = res; this.ws.onerror = rej; });
  }
  send(method, params = {}) {
    const id = ++this.id;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }
}

async function connect(profile) {
  for (let i = 0; i < 100; i++) {
    try {
      const port = fs.readFileSync(path.join(profile, "DevToolsActivePort"), "utf8").split("\n")[0];
      const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      const page = targets.find((t) => t.type === "page");
      if (page) { const cdp = new Cdp(page.webSocketDebuggerUrl); await cdp.ready; return cdp; }
    } catch (_) {}
    await sleep(100);
  }
  throw new Error("no browser: set CHROME to a Chromium or Chrome binary");
}

const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

async function main() {
  fs.mkdirSync(OUT, { recursive: true });
  const profile = fs.mkdtempSync(path.join(require("os").tmpdir(), "transition-"));
  const chrome = spawn(CHROME, [
    "--headless=new", "--no-sandbox", ...GL,
    `--user-data-dir=${profile}`, "--remote-debugging-port=0", "--remote-allow-origins=*", "about:blank",
  ], { stdio: "ignore" });
  let results = null;
  try {
    const cdp = await connect(profile);
    await cdp.send("Page.enable");
    await cdp.send("Runtime.enable");
    await cdp.send("Emulation.setDeviceMetricsOverride", { width: 960, height: 540, deviceScaleFactor: 1, mobile: false });
    await cdp.send("Page.navigate", { url: `${BASE}transition.html?check` });
    for (let i = 0; i < 1200 && !results; i++) {
      await sleep(250);
      const r = await cdp.send("Runtime.evaluate", { expression: `document.getElementById('results').textContent`, returnByValue: true });
      const txt = r.result.value;
      if (txt && txt.trim().startsWith("[")) results = JSON.parse(txt);
    }
    if (!results) throw new Error("the transition page never answered");
    for (const kind of TRANSITIONS) {
      await cdp.send("Emulation.setDeviceMetricsOverride", { width: FILM[0], height: FILM[1], deviceScaleFactor: 1, mobile: false });
      await cdp.send("Page.navigate", { url: `${BASE}transition.html?film=${kind}` });
      await sleep(1500);
      const { data } = await cdp.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(OUT, `${kind}.png`), Buffer.from(data, "base64"));
      console.log(`film ${kind} ${path.join(OUT, `${kind}.png`)}`);
    }
  } finally {
    chrome.kill();
    await sleep(300);
    try { fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch (_) {}
  }

  let failing = 0;
  let html = `<!doctype html><meta charset=utf-8><title>transitions</title><style>body{background:#0b0d10;color:#dde;font:14px/1.45 system-ui;margin:2em}h2{margin:1.6em 0 .2em;font:600 17px ui-monospace,monospace}img{width:100%;margin:2px 0;border:1px solid #223}table{border-collapse:collapse}td{padding:1px 12px 1px 0;vertical-align:top}.ok{color:#7d8}.bad{color:#f66;font-weight:700}</style><h1>cut transitions</h1>`;
  let body = "";
  for (const r of results) {
    const failed = r.checks.some((c) => !c.pass);
    if (failed) failing++;
    console.log(`${failed ? "FAIL" : "ok  "} ${r.kind}`);
    for (const c of r.checks.filter((c) => !c.pass)) console.log(`       FAIL ${c.check}: ${c.said}`);
    body += `<h2 class=${failed ? "bad" : "ok"}>${esc(r.kind)}</h2><table>`;
    for (const c of r.checks) body += `<tr><td class=${c.pass ? "ok" : "bad"}>${c.pass ? "pass" : "FAIL"}</td><td>${esc(c.check)}</td><td>${esc(c.said)}</td></tr>`;
    body += "</table>";
    if (fs.existsSync(path.join(OUT, `${r.kind}.png`))) body += `<img src="${r.kind}.png" title="${r.kind}">`;
  }
  html += `<p>Each transition runs between ${TRANSITIONS.length === 0 ? "" : "dead-blade"} (outgoing) and dead-ripple (incoming), two real Canvas 2D cuts, at 960x540 in headless Chromium, composited the way the page's two canvases do. The filmstrip is five frames: 0, 0.25, 0.5, 0.75 and 1.</p>` + body;
  fs.writeFileSync(path.join(OUT, "index.html"), html);
  fs.writeFileSync(path.join(OUT, "report.json"), JSON.stringify({ transitions: results }, null, 2));
  console.log(path.join(OUT, "index.html"));
  process.exit(failing ? 1 : 0);
}

main().catch((e) => { console.error(String(e && e.message || e)); process.exit(2); });
