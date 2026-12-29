#!/usr/bin/env node
// The cut validator's driver: headless Chromium over the DevTools protocol
// against the harness page's ?check mode, then a picture of each cut over the
// busy backdrop, a page to read it all on, and report.json. Exits 1 if a cut
// fails a check.
//
//   OUT=<dir> PORT=<port> CHROME=<binary> node check.js <cut> [<cut> ...]
const { spawn } = require("child_process");
const fs = require("fs");
const path = require("path");

const CHROME = process.env.CHROME || "chromium";
const PORT = process.env.PORT || "8791";
const OUT = process.env.OUT || path.resolve(__dirname, "check");
const BASE = `http://127.0.0.1:${PORT}/`;
const TIMES = [5, 10, 30];
// a type cut must also hold a phrase this long
const LONG = "VIVA LA UNDERGROUND";
// where a passing cut with no thumbnail gets one written (unset: none are)
const THUMBS = process.env.THUMBS || "";
const names = process.argv.slice(2);
// WebGL for the cuts that want it: the Mac's own GPU, a software one elsewhere
// (hive's linux hosts have none). CHROME_GL overrides.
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

// Chrome picks its own DevTools port (several harnesses may run on one host)
// and writes it into its profile.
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
  if (!names.length) { console.error("usage: check.js <cut> [<cut> ...]"); process.exit(64); }
  fs.mkdirSync(OUT, { recursive: true });
  const profile = fs.mkdtempSync(path.join(require("os").tmpdir(), "cut-check-"));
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
    // the page is told when its WebGL is the CPU's (the renderer's own name is not always readable)
    const soft = GL.some((f) => f.includes("swiftshader")) ? "&softgl=1" : "";
    await cdp.send("Page.navigate", { url: `${BASE}?check=${names.join(",")}${soft}` });
    for (let i = 0; i < 1200 && !results; i++) {
      await sleep(250);
      const r = await cdp.send("Runtime.evaluate", { expression: `document.getElementById('results').textContent`, returnByValue: true });
      const txt = r.result.value;
      if (txt && txt.trim().startsWith("[")) results = JSON.parse(txt);
    }
    if (!results) throw new Error("the page never answered");
    for (const r of results) {
      r.shots = [];
      if (r.checks.some((c) => c.check === "loads" && !c.pass)) continue;
      for (const t of TIMES) {
        await cdp.send("Page.navigate", { url: `${BASE}?cut=${r.name}&t=${t}` });
        await sleep(1200);
        const { data } = await cdp.send("Page.captureScreenshot", { format: "png" });
        const file = `${r.name}-t${t}.png`;
        fs.writeFileSync(path.join(OUT, file), Buffer.from(data, "base64"));
        r.shots.push(file);
      }
      // a cut that sets the tracker's word is also shown with a long phrase
      const source = await (await fetch(`${BASE}cuts/${r.name}.js`)).text();
      if (source.includes("CUT_TEXT")) {
        await cdp.send("Page.navigate", { url: `${BASE}?cut=${r.name}&t=10&text=${encodeURIComponent(LONG)}` });
        await sleep(1200);
        const { data } = await cdp.send("Page.captureScreenshot", { format: "png" });
        const file = `${r.name}-long.png`;
        fs.writeFileSync(path.join(OUT, file), Buffer.from(data, "base64"));
        r.shots.push(file);
      }
    }
    // a cut with no thumbnail gets one: 320x180 on black, as V1Z's are
    if (THUMBS) {
      fs.mkdirSync(THUMBS, { recursive: true });
      await cdp.send("Emulation.setDeviceMetricsOverride", { width: 320, height: 180, deviceScaleFactor: 1, mobile: false });
      for (const r of results) {
        const file = path.join(THUMBS, `${r.name}.jpg`);
        if (fs.existsSync(file) || r.checks.some((c) => !c.pass)) continue;
        await cdp.send("Page.navigate", { url: `${BASE}?cut=${r.name}&t=30&thumb=1` });
        await sleep(1200);
        const { data } = await cdp.send("Page.captureScreenshot", { format: "jpeg", quality: 82 });
        fs.writeFileSync(file, Buffer.from(data, "base64"));
        console.log(`thumbnail ${file}`);
      }
    }
  } finally {
    chrome.kill();
    await sleep(300);
    try { fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch (_) {}
  }

  let failing = 0;
  let html = `<!doctype html><meta charset=utf-8><title>cuts</title><style>body{background:#0b0d10;color:#dde;font:14px/1.45 system-ui;margin:2em}h2{margin:1.6em 0 .2em;font:600 17px ui-monospace,monospace}img{width:32%;margin:2px;border:1px solid #223}table{border-collapse:collapse}td{padding:1px 12px 1px 0;vertical-align:top}.ok{color:#7d8}.bad{color:#f66;font-weight:700}small{color:#789}</style><h1>cuts</h1>`;
  let body = "";
  for (const r of results) {
    const failed = r.checks.some((c) => !c.pass);
    if (failed) failing++;
    console.log(`${failed ? "FAIL" : "ok  "} ${r.name}${r.ms == null ? "" : `  ${r.ms} ms a frame, worst ${r.worst}`}`);
    for (const c of r.checks.filter((c) => !c.pass)) console.log(`       FAIL ${c.check}: ${c.said}`);
    body += `<h2 class=${failed ? "bad" : "ok"}>${esc(r.name)} <small>${esc(r.kind || "")}${r.ms == null ? "" : `, ${r.ms} ms a frame here`}</small></h2><table>`;
    for (const c of r.checks) body += `<tr><td class=${c.pass ? "ok" : "bad"}>${c.pass ? "pass" : "FAIL"}</td><td>${esc(c.check)}</td><td>${esc(c.said)}</td></tr>`;
    body += "</table>" + r.shots.map((s) => `<img src="${s}" title="${s}">`).join("");
  }
  html += `<p>${results.length} cuts, ${failing} failing. Each played 7 s of the stand-in track (124 BPM, a drop every 16 bars) on nothing at 960x540 in headless Chromium, read back and judged; the pictures are the cut over the harness's busy backdrop at 5, 10 and 30 s.</p>` + body;
  fs.writeFileSync(path.join(OUT, "index.html"), html);
  fs.writeFileSync(path.join(OUT, "report.json"), JSON.stringify({ cuts: results }, null, 2));
  console.log(path.join(OUT, "index.html"));
  process.exit(failing ? 1 : 0);
}

main().catch((e) => { console.error(String(e && e.message || e)); process.exit(2); });
