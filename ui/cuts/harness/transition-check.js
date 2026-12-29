// The transitions harness: run each transition kind between two real cuts and
// check the mid-way and end frames, for the merge report. It imports the same
// transition math the droid's display page uses (/transition.js), draws the two
// cuts through V1Z's own kit, and composites them the way the page's canvases
// do (opacity for the uniform kinds, the soft mask for wipe and iris).
//
//   ?check            run every check, write the results to #results
//   ?film=wipe        draw the wipe filmstrip (five frames) into #stage

import {
  TRANSITIONS,
  flashAlpha,
  incomingAlpha,
  incomingLive,
  outgoingAlpha,
  outgoingLive,
} from "/transition.js";
import { paint, choiceSet, laneSet } from "/cuts/kit/kit.js";

const W = 960, H = 540;
// the two real cuts the transitions run between (both Canvas 2D, so the pixels
// read straight back on every host)
const OUT_NAME = "dead-blade";
const IN_NAME = "dead-ripple";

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

function open2d(anim, { h, w }) {
  const canvas = Object.assign(document.createElement("canvas"), { height: h, width: w });
  const ctx = canvas.getContext("2d");
  seeThrough2d(ctx);
  return { canvas, ctx, is2d: true, kind: "2d" };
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

async function loadKit() {
  return { paint, choiceSet, laneSet };
}

async function drawCut(name, t) {
  const kit = await loadKit();
  const { default: anim } = await import(`/cuts/${name}.js`);
  const shape = shapeOf([W, H]);
  const view = open2d(anim, shape);
  const reading = makeReading();
  const member = { ...reading, choices: kit.choiceSet(anim), from: t, lanes: kit.laneSet(anim) };
  kit.paint(view, anim, t, member, shape);
  return view;
}

function pixels(view) {
  return view.ctx.getImageData(0, 0, W, H).data;
}

// Composite the two cuts' frames at progress p, the way the page's two stacked
// canvases do: outgoing under incoming, each by its alpha (a cut that has been
// dropped no longer contributes). Returns ImageData.
function composite(outPx, inPx, kind, p) {
  const out = new Uint8ClampedArray(W * H * 4);
  const outLive = outgoingLive(kind, p);
  const inLive = incomingLive(kind, p);
  for (let i = 0, j = 0; i < out.length; i += 4, j++) {
    const x = (j % W) / W, y = Math.floor(j / W) / H;
    const oa = (outLive ? outgoingAlpha(kind, p) : 0) * (outPx[i + 3] / 255);
    const ia = (inLive ? incomingAlpha(kind, p, x, y) : 0) * (inPx[i + 3] / 255);
    const a = oa + ia - oa * ia;
    if (a <= 0) continue;
    const or = outPx[i] * oa * (1 - ia) + inPx[i] * ia;
    const og = outPx[i + 1] * oa * (1 - ia) + inPx[i + 1] * ia;
    const ob = outPx[i + 2] * oa * (1 - ia) + inPx[i + 2] * ia;
    out[i] = or / a;
    out[i + 1] = og / a;
    out[i + 2] = ob / a;
    out[i + 3] = a * 255;
  }
  return out;
}

function counts(outPx, inPx, kind, p) {
  let outLit = 0, inLit = 0, any = 0;
  const outLive = outgoingLive(kind, p);
  const inLive = incomingLive(kind, p);
  for (let i = 0, j = 0; i < outPx.length; i += 4, j++) {
    const x = (j % W) / W, y = Math.floor(j / W) / H;
    const oa = (outLive ? outgoingAlpha(kind, p) : 0) * (outPx[i + 3] / 255);
    const ia = (inLive ? incomingAlpha(kind, p, x, y) : 0) * (inPx[i + 3] / 255);
    if (oa > 4 / 255) outLit++;
    if (ia > 4 / 255) inLit++;
    if (oa + ia - oa * ia > 4 / 255) any++;
  }
  return { outLit, inLit, any };
}

async function check() {
  const outView = await drawCut(OUT_NAME, 30);
  const inView = await drawCut(IN_NAME, 30);
  const outPx = pixels(outView);
  const inPx = pixels(inView);
  const results = [];
  for (const kind of TRANSITIONS) {
    const checks = [];
    const say = (check, pass, said) => checks.push({ check, pass, said });
    const mid = counts(outPx, inPx, kind, 0.5);
    const end = counts(outPx, inPx, kind, 1);
    // mid-way: both cuts present, for the kinds that cross
    if (kind === "fade" || kind === "wipe" || kind === "iris") {
      say("both cuts mid-way", mid.outLit > 0 && mid.inLit > 0,
        `${kind} mid-way: ${mid.outLit} outgoing px, ${mid.inLit} incoming px lit`);
    }
    // the frame is never blank mid-FADE (and mid-wipe/iris, which never dip)
    if (kind === "fade") {
      say("never blank mid-FADE", mid.any > 0, `${mid.any} px lit mid-FADE`);
    }
    // ends on the incoming cut alone
    say("ends on the incoming alone", end.outLit === 0 && end.inLit > 0,
      `at the end: ${end.outLit} outgoing px, ${end.inLit} incoming px lit`);
    // one canvas remains after: the outgoing is dropped, the incoming stays
    say("one canvas remains", outgoingLive(kind, 1) === false && incomingLive(kind, 1) === true,
      `outgoing live at end: ${outgoingLive(kind, 1)}, incoming: ${incomingLive(kind, 1)}`);
    results.push({ kind, checks });
  }
  document.getElementById("results").textContent = JSON.stringify(results);
  document.title = "transition-done";
}

async function film(kind) {
  const stage = document.getElementById("stage");
  stage.innerHTML = "";
  const outView = await drawCut(OUT_NAME, 30);
  const inView = await drawCut(IN_NAME, 30);
  const outPx = pixels(outView);
  const inPx = pixels(inView);
  const frames = [0, 0.25, 0.5, 0.75, 1];
  const strip = document.createElement("canvas");
  strip.width = W * frames.length;
  strip.height = H;
  const sctx = strip.getContext("2d");
  frames.forEach((p, i) => {
    const frame = composite(outPx, inPx, kind, p);
    // the white burst is part of FLASH's look
    if (kind === "flash") {
      const white = Math.round(flashAlpha(kind, p) * 255);
      for (let k = 0; k < frame.length; k += 4) {
        frame[k] = frame[k] * (1 - flashAlpha(kind, p)) + white;
        frame[k + 1] = frame[k + 1] * (1 - flashAlpha(kind, p)) + white;
        frame[k + 2] = frame[k + 2] * (1 - flashAlpha(kind, p)) + white;
        frame[k + 3] = 255;
      }
    }
    sctx.putImageData(new ImageData(frame, W, H), i * W, 0);
  });
  stage.append(strip);
  document.title = "transition-done";
}

const q = new URLSearchParams(location.search);
if (q.has("check")) {
  check().catch((e) => {
    document.getElementById("results").textContent = JSON.stringify([{ error: String(e && e.stack || e) }]);
    document.title = "transition-done";
  });
} else if (q.has("film")) {
  film(q.get("film")).catch((e) => { console.error(e); document.title = "transition-failed"; });
}
