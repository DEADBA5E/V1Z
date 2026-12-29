// The deadsh0w cuts harness: draws each dead-* cut through V1Z's own kit and
// layer over a busy backdrop, and times it, for the merge report.
//
// It imports V1Z's compiled kit (`kit.js`) for `paint`/`choiceSet`/`laneSet`,
// and reproduces the layer's `shapeOf`, `open`, `seeThrough2d` and
// `seeThroughGl` verbatim from web/ui/src/cuts/layer.ts, so a cut is
// opened and drawn exactly as the droid's page opens and draws it.
import { paint, choiceSet, laneSet } from "/cuts/kit/kit.js";

// What the droid's page gives a type cut: the face, loaded before a frame is
// drawn, and the word (?text= here; the tracker's CUT TEXT on the droid).
try { document.fonts.add(await new FontFace("Stencil Gothic", "url(/cuts/font/StencilGothic.ttf)").load()); } catch (_) {}
globalThis.CUT_TEXT = new URLSearchParams(location.search).get("text") || undefined;

const CUTS = ["dead-mandelbrot", "dead-borders-burn", "dead-blade", "dead-ripple", "dead-tide"];
const W = window.innerWidth, H = window.innerHeight;

// --- V1Z's layer, inlined verbatim (web/ui/src/cuts/layer.ts) ---
function shapeOf([w, h]) {
  const frame = { h, w, x: 0, y: 0 };
  return { guides: [], h, keep: false, name: "screen", portrait: h > w * 1.5, safe: frame, subject: frame, w };
}

function seeThrough2d(ctx) {
  const fillRect = ctx.fillRect.bind(ctx);
  ctx.fillRect = (x, y, w, h) => {
    const { height, width } = ctx.canvas;
    const backdrop = x <= 0 && y <= 0 && x + w >= width && y + h >= height && ctx.globalAlpha === 1 && typeof ctx.fillStyle === "string";
    if (!backdrop) fillRect(x, y, w, h);
  };
}

function seeThroughGl(gl) {
  const { ONE, ONE_MINUS_SRC_ALPHA } = gl;
  const [blend, clear] = [gl.blendFuncSeparate.bind(gl), gl.clearColor.bind(gl)];
  gl.blendFuncSeparate = (src, dst) => blend(src, dst, ONE, ONE_MINUS_SRC_ALPHA);
  gl.clearColor = () => clear(0, 0, 0, 0);
}

function open(anim, { h, w }) {
  const canvas = Object.assign(document.createElement("canvas"), { height: h, width: w });
  for (const kind of [anim.context ?? "2d"].flat()) {
    if (kind === "2d") {
      const ctx = canvas.getContext("2d");
      if (!ctx) continue;
      seeThrough2d(ctx);
      return { canvas, ctx, is2d: true, kind };
    }
    const ctx = canvas.getContext(kind, { alpha: true, antialias: false });
    if (!ctx) continue;
    seeThroughGl(ctx);
    return { canvas, ctx, is2d: false, kind };
  }
  throw new Error("no canvas context");
}

// --- a stand-in reading: a 124 BPM track, phrases every 8 bars, drops every 16 ---
function makeReading() {
  const bpm = 124;
  const len = 60 / bpm;
  const beatsPerBar = 4;
  const barLen = len * beatsPerBar;
  const duration = 180;
  const count = Math.ceil(duration / len);
  const beats = Array.from({ length: count }, (_, i) => i * len);
  const bars = beats.filter((_, i) => i % beatsPerBar === 0);
  const bar_beat = beats.map((_, i) => (i % beatsPerBar === 0 ? i : -1)).filter((i) => i >= 0);

  const hz = 20;
  const n = Math.floor(duration * hz);
  const low = new Array(n), mid = new Array(n), high = new Array(n), full = new Array(n);
  const drops = new Set();
  const moments = [];
  for (let bar = 0; bar * barLen < duration; bar++) {
    const t = bar * barLen;
    if (bar % 8 === 0) moments.push({ bar: bar + 1, kind: "phrase", strength: 1, t });
    if (bar % 16 === 8) { moments.push({ bar: bar + 1, kind: "drop", strength: 1, t }); drops.add(Math.round(t / len)); }
  }
  moments.sort((a, b) => a.t - b.t);

  for (let i = 0; i < n; i++) {
    const t = i / hz;
    // a build toward each drop, then a release: energy rises across 16 bars and
    // spikes at the drop, with the bands separating as it does
    const cyc = (t % (barLen * 16)) / (barLen * 16);
    const build = Math.pow(cyc, 1.4);
    let spike = 0;
    for (const dt of drops) {
      const s = Math.exp(-Math.pow((t - dt * len) / 0.4, 2));
      if (s > spike) spike = s;
    }
    const env = 0.25 + 0.5 * build + 0.25 * spike;
    low[i] = Math.min(1, env * (0.6 + 0.4 * Math.sin(t * 1.7)));
    mid[i] = Math.min(1, env * (0.5 + 0.5 * Math.sin(t * 2.3 + 1)));
    high[i] = Math.min(1, (0.2 + 0.6 * build) * (0.5 + 0.5 * Math.sin(t * 3.1 + 2)) + 0.3 * spike);
    full[i] = (low[i] + mid[i] + high[i]) / 3;
  }

  return {
    live: false,
    bar_beat,
    bars,
    beats,
    beats_per_bar: beatsPerBar,
    bpm,
    cues: { mix16: [], novelty8: [] },
    derived: moments,
    duration,
    energy: { full, high, hz, low, mid },
    key: { camelot: "8A", confidence: 1, label: "8A" },
    moments,
    novelty: beats.map(() => 0),
    phrases: moments.map((m) => m.t),
    slug: "harness",
    title: "stand-in",
    wave: new Uint8Array(3),
    waveform: { count: 1, entry_bytes: 3, kind: "three_band_detail", rate: 1 / duration },
  };
}

async function loadKit() { return { paint, choiceSet, laneSet }; }

async function drawCut(name, t) {
  const stage = document.getElementById("stage");
  stage.innerHTML = "";
  const kit = await loadKit();
  const { default: anim } = await import(`/cuts/${name}.js`);
  const shape = shapeOf([W, H]);
  const view = open(anim, shape);
  stage.append(view.canvas);
  const reading = makeReading();
  const member = { ...reading, choices: kit.choiceSet(anim), from: t, lanes: kit.laneSet(anim) };
  kit.paint(view, anim, t, member, shape);
  return view;
}

async function bench() {
  const kit = await loadKit();
  const reading = makeReading();
  const out = [];
  for (const name of CUTS) {
    let anim;
    try { anim = (await import(`/cuts/${name}.js`)).default; } catch (e) { out.push({ name, error: String(e && e.stack || e) }); continue; }
    const shape = shapeOf([W, H]);
    const view = open(anim, shape);
    const member = { ...reading, choices: kit.choiceSet(anim), from: 0, lanes: kit.laneSet(anim) };
    // warm the cut, then time 60 frames twice: once CPU-only (the layer's own
    // judgement window), and once GPU-inclusive (a readback drains the pipeline).
    const t0 = 5;
    for (let f = 0; f < 15; f++) { try { kit.paint(view, anim, t0 + f / 60, member, shape); } catch (e) { out.push({ name, error: String(e && e.stack || e) }); break; } }
    const cpu = [];
    for (let f = 15; f < 15 + 60; f++) {
      const t = t0 + f / 60;
      const s = performance.now();
      try { kit.paint(view, anim, t, member, shape); } catch (e) { out.push({ name, error: String(e && e.stack || e) }); break; }
      cpu.push(performance.now() - s);
    }
    if (cpu.length < 60) { if (!out.length || out[out.length - 1].name !== name) out.push({ name, error: "no frames" }); continue; }
    const gpu = [];
    for (let f = 15; f < 15 + 60; f++) {
      const t = t0 + f / 60;
      const s = performance.now();
      kit.paint(view, anim, t, member, shape);
      if (!view.is2d) view.ctx.readPixels(0, 0, 1, 1, view.ctx.RGBA, view.ctx.UNSIGNED_BYTE, new Uint8Array(4));
      gpu.push(performance.now() - s);
    }
    const mean = (a) => a.reduce((x, y) => x + y, 0) / a.length;
    out.push({ name, cpu: +mean(cpu).toFixed(3), gpu: view.is2d ? null : +mean(gpu).toFixed(2), max: +Math.max(...cpu).toFixed(3), frames: cpu.length });
  }
  document.getElementById("results").textContent = JSON.stringify(out);
  document.title = "bench-done";
}

async function verify() {
  const kit = await loadKit();
  const reading = makeReading();
  const out = [];
  for (const name of CUTS) {
    const anim = (await import(`/cuts/${name}.js`)).default;
    const shape = shapeOf([W, H]);
    const view = open(anim, shape);
    const member = { ...reading, choices: kit.choiceSet(anim), from: 0, lanes: kit.laneSet(anim) };
    const t = 30;
    kit.paint(view, anim, t, member, shape);
    let covered = 0, luma = 0, n = 0;
    if (view.is2d) {
      const d = view.ctx.getImageData(0, 0, W, H).data;
      for (let i = 0; i < d.length; i += 4) {
        const a = d[i + 3];
        if (a > 4) { covered++; n++; luma += (0.2126 * d[i] + 0.7152 * d[i + 1] + 0.0722 * d[i + 2]) / 255; }
      }
    } else {
      const px = new Uint8Array(W * H * 4);
      view.ctx.readPixels(0, 0, W, H, view.ctx.RGBA, view.ctx.UNSIGNED_BYTE, px);
      for (let i = 0; i < px.length; i += 4) {
        const a = px[i + 3];
        if (a > 4) { covered++; n++; luma += (0.2126 * px[i] + 0.7152 * px[i + 1] + 0.0722 * px[i + 2]) / 255; }
      }
    }
    out.push({ name, coveredPct: +(100 * covered / (W * H)).toFixed(2), meanLuma: n ? +(luma / n).toFixed(3) : 0 });
  }
  document.getElementById("results").textContent = JSON.stringify(out);
  document.title = "bench-done";
}

// --- the validator: every named cut drawn on nothing, read back and judged ---
// What a cut must do: load, draw without throwing, put something on the
// frame, move, leave the scene under it showing, and cost little enough.
const CPU_MS = 4;      // mean ms a frame here; the phone's WebView is a few times slower
const WORST_MS = 16;   // 98 frames in 100 within a frame
const OPAQUE = 0.9;    // a cut hiding more than this much of the frame is a scene, not a cut

function readBack(view) {
  if (view.is2d) return view.ctx.getImageData(0, 0, W, H).data;
  const px = new Uint8Array(W * H * 4);
  view.ctx.readPixels(0, 0, W, H, view.ctx.RGBA, view.ctx.UNSIGNED_BYTE, px);
  return px;
}

function shares(px) {
  let lit = 0, solid = 0;
  for (let i = 3; i < px.length; i += 4) { if (px[i] > 4) lit++; if (px[i] > 128) solid++; }
  const n = px.length / 4;
  return { lit: lit / n, solid: solid / n };
}

function differs(a, b) {
  let n = 0;
  for (let i = 0; i < a.length; i += 4) {
    if (Math.abs(a[i] - b[i]) > 8 || Math.abs(a[i + 1] - b[i + 1]) > 8 || Math.abs(a[i + 2] - b[i + 2]) > 8 || Math.abs(a[i + 3] - b[i + 3]) > 8) n++;
  }
  return n / (a.length / 4);
}

async function check(names) {
  const kit = await loadKit();
  const reading = makeReading();
  const out = [];
  for (const name of names) {
    const checks = [];
    const say = (check, pass, said) => checks.push({ check, pass, said });
    let anim;
    try {
      anim = (await import(`/cuts/${name}.js`)).default;
      if (!anim || typeof anim.draw !== "function") throw new Error("no default export with a draw()");
      say("loads", true, "");
    } catch (e) { say("loads", false, String(e && e.message || e)); out.push({ name, checks }); continue; }
    const shape = shapeOf([W, H]);
    let view, member;
    try {
      view = open(anim, shape);
      member = { ...reading, choices: kit.choiceSet(anim), from: 0, lanes: kit.laneSet(anim) };
    } catch (e) { say("draws", false, String(e && e.message || e)); out.push({ name, checks }); continue; }
    // play it from 5 s at 60 a second: the pictures at 10 s and 12 s, the cost of every frame after the first second
    const cost = [];
    let at10 = null, at12 = null, most = { lit: 0, solid: 0 }, threw = null;
    for (let f = 0; f <= 7 * 60 + 1 && !threw; f++) {
      const t = 5 + f / 60;
      const s = performance.now();
      let spent = 0;
      try {
        kit.paint(view, anim, t, member, shape);
        spent = performance.now() - s;
        // make the browser do the work it has put off, so it is in the cost:
        // but on a host with no GPU that work (the canvas's raster) is the
        // CPU's and says nothing of a phone's, so there it is left out
        if (f % 10 === 0) {
          const flush = performance.now();
          if (view.is2d) view.ctx.getImageData(0, 0, 1, 1); else view.ctx.finish();
          if (!softwareGl()) spent += performance.now() - flush;
        }
      } catch (e) { threw = e; break; }
      if (f >= 60) cost.push(spent);
      if (f === 300) { at10 = readBack(view); const sh = shares(at10); most = sh; }
      if (f === 420) { at12 = readBack(view); const sh = shares(at12); if (sh.lit > most.lit) most = sh; }
    }
    if (threw) { say("draws", false, String(threw && threw.message || threw)); out.push({ name, checks }); continue; }
    say("draws", true, "");
    say("not empty", most.lit > 0.002, `${(100 * most.lit).toFixed(1)}% of the frame is lit`);
    const moved = differs(at10, at12);
    say("moves", moved > 0.002, `${(100 * moved).toFixed(1)}% of the picture changed in 2 s`);
    say("leaves the scene showing", most.solid < OPAQUE, `${(100 * most.solid).toFixed(0)}% of the frame is covered (${100 * OPAQUE}% allowed)`);
    // the limits are an M1 Max's, scaled to this machine by a fixed piece of
    // arithmetic timed here; the "worst" judged is the frame only 2 in 100
    // are slower than, so one hitch of the host's does not fail a cut
    const scale = Math.max(1, jsYardstick() / JS_REF);
    const sorted = [...cost].sort((x, y) => x - y);
    const mean = cost.reduce((x, y) => x + y, 0) / cost.length, worst = sorted[Math.floor(sorted.length * 0.98)], peak = sorted[sorted.length - 1];
    // WebGL drawn by the CPU (a host with no GPU) says nothing of a phone's:
    // a WebGL cut's cost is not judged there. Canvas 2D is judged everywhere.
    if (!view.is2d && softwareGl()) say("fast enough", true, `not judged here (WebGL is drawn by the CPU on this machine): mean ${mean.toFixed(2)} ms, worst frame ${worst.toFixed(1)} ms`);
    else say("fast enough", mean <= CPU_MS * scale && worst <= WORST_MS * scale, `mean ${mean.toFixed(2)} ms of ${(CPU_MS * scale).toFixed(1)} allowed here, 98 in 100 frames under ${worst.toFixed(1)} ms of ${(WORST_MS * scale).toFixed(0)} (the slowest ${peak.toFixed(1)}); this machine is ${scale.toFixed(2)}x the reference${softwareGl() ? "; no GPU here, so the canvas's raster is not in the time, only the cut's own JavaScript" : ""}`);
    out.push({ name, kind: view.kind, ms: +mean.toFixed(3), worst: +worst.toFixed(2), checks });
  }
  document.getElementById("results").textContent = JSON.stringify(out);
  document.title = "bench-done";
}

// How fast this machine runs JavaScript: the best of several runs of a fixed
// loop, in ms. JS_REF is that on the machine the limits were set on.
const JS_REF = 27.9; // an Apple M1 Max, headless Chrome
let yard;
function jsYardstick() {
  if (yard !== undefined) return yard;
  yard = Infinity;
  for (let k = 0; k < 9; k++) {
    const s = performance.now();
    let x = 0.37, sum = 0;
    for (let i = 0; i < 2000000; i++) { x = (x * 1.731 + (i & 7) * 0.125) % 1; sum += Math.sqrt(x * x + 0.25); }
    yard = Math.min(yard, performance.now() - s);
    if (sum < 0) yard = 0;
  }
  return yard;
}

let software;
function softwareGl() {
  if (software === undefined && new URLSearchParams(location.search).has("softgl")) software = true;
  if (software === undefined) {
    const gl = document.createElement("canvas").getContext("webgl2");
    const info = gl && gl.getExtension("WEBGL_debug_renderer_info");
    const name = gl ? String(gl.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : gl.RENDERER)) : "";
    software = /swiftshader|llvmpipe|software/i.test(name);
  }
  return software;
}

const q = new URLSearchParams(location.search);
if (q.has("check")) {
  check(q.get("check").split(",").filter(Boolean)).catch((e) => { document.getElementById("results").textContent = JSON.stringify([{ name: "harness", checks: [{ check: "runs", pass: false, said: String(e && e.stack || e) }] }]); document.title = "bench-done"; });
} else if (q.has("verify")) {
  verify().catch((e) => { document.getElementById("results").textContent = JSON.stringify([{ error: String(e && e.stack || e) }]); document.title = "bench-done"; });
} else if (q.has("bench")) {
  bench().catch((e) => { document.getElementById("results").textContent = JSON.stringify([{ error: String(e && e.stack || e) }]); document.title = "bench-done"; });
} else {
  if (q.has("thumb")) document.body.style.background = "#000";
  const name = q.get("cut");
  const t = parseFloat(q.get("t") || "5");
  drawCut(name, t)
    .then(() => { document.title = "shot-done"; })
    .catch((e) => { console.error(e); document.title = "shot-failed"; });
}
