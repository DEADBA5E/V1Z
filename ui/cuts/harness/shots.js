#!/usr/bin/env node
// Drive headless Chromium over the DevTools protocol against the harness:
// a screenshot of each cut at each of a few times, and a bench run whose
// mean ms/frame the harness reports. Wall-clock timing, so the bench's
// performance.now() is real (not headless virtual time).
const { spawn } = require("child_process");
const fs = require("fs");
const path = require("path");

const CHROME = process.env.CHROME || "chromium";
const PORT = process.env.PORT || "8791";
const OUT = process.env.OUT || path.resolve(__dirname, "shots");
const CUTS = ["dead-mandelbrot", "dead-borders-burn", "dead-blade", "dead-ripple", "dead-tide"];
const TIMES = [5, 30, 120];
const BASE = `http://127.0.0.1:${PORT}/`;
const CDP_PORT = 9223;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function launch() {
  return spawn(CHROME, [
    "--headless=new", "--no-sandbox", "--use-angle=swiftshader", "--enable-unsafe-swiftshader",
    `--remote-debugging-port=${CDP_PORT}`, "--remote-allow-origins=*", "about:blank",
  ], { stdio: "ignore" });
}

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
  close() { try { this.ws.close(); } catch (_) {} }
}

async function connect() {
  for (let i = 0; i < 60; i++) {
    try {
      const r = await fetch(`http://127.0.0.1:${CDP_PORT}/json`);
      const targets = await r.json();
      const page = targets.find((t) => t.type === "page");
      if (page) {
        const cdp = new Cdp(page.webSocketDebuggerUrl);
        await cdp.ready;
        return cdp;
      }
    } catch (_) {}
    await sleep(100);
  }
  throw new Error("no CDP endpoint");
}

async function main() {
  fs.mkdirSync(OUT, { recursive: true });
  const chrome = launch();
  let cdp;
  try {
    cdp = await connect();
    await cdp.send("Page.enable");
    await cdp.send("Runtime.enable");

    const shots = [];
    for (const name of CUTS) {
      for (const t of TIMES) {
        await cdp.send("Emulation.setDeviceMetricsOverride", { width: 960, height: 540, deviceScaleFactor: 1, mobile: false });
        await cdp.send("Page.navigate", { url: `${BASE}?cut=${name}&t=${t}` });
        await sleep(1200);
        const file = path.join(OUT, `${name}-t${t}.png`);
        const { data } = await cdp.send("Page.captureScreenshot", { format: "png" });
        fs.writeFileSync(file, Buffer.from(data, "base64"));
        shots.push({ name, t, file, bytes: Buffer.from(data, "base64").length });
        console.log(`shot ${name} t=${t} ${file}`);
      }
    }

    // bench: real wall-clock timing, no virtual time
    await cdp.send("Emulation.setDeviceMetricsOverride", { width: 960, height: 540, deviceScaleFactor: 1, mobile: false });
    await cdp.send("Page.navigate", { url: `${BASE}?bench` });
    let results = null;
    for (let i = 0; i < 100; i++) {
      await sleep(250);
      const r = await cdp.send("Runtime.evaluate", { expression: `document.getElementById('results').textContent`, returnByValue: true });
      const txt = r.result.value;
      if (txt && txt.trim().startsWith("[")) { try { results = JSON.parse(txt); } catch (_) {} break; }
    }

    const out = { shots, bench: results || [{ error: "no bench result" }] };
    fs.writeFileSync(path.join(OUT, "report.json"), JSON.stringify(out, null, 2));
    console.log("\nbench (mean ms / frame, wall clock):");
    for (const r of results || []) console.log(`  ${r.name}: ${r.error ? "ERROR " + r.error : (r.gpu == null ? r.cpu + " ms cpu" : r.cpu + " ms cpu, " + r.gpu + " ms gpu (SwiftShader)")}`);
  } finally {
    if (cdp) cdp.close();
    chrome.kill();
  }
}

main().catch((e) => { console.error(e); process.exit(1); });
