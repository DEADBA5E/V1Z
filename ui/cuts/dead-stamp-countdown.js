// dead-stamp-countdown — a countdown of bars, in the face.
//
// The word is the face, drawn as a thin stencil; inside its own strokes a
// stack of bars counts the bars left until the drop, the top bar thinning as
// each bar passes and light sweeping down through what remains. On the drop
// the whole word lights solid — the stamp — and the countdown starts again.
// The scene shows through the gaps between bars and everywhere outside the word.

const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();
const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz;
  const u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const at = (arr) => arr[i] + (arr[j] - arr[i]) * f;
  return { beat: b, phase, bar, low: at(e.low), mid: at(e.mid), high: at(e.high), full: at(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

function nextDrop(r, t) {
  for (const m of r.moments) if (m.kind === "drop" && m.t >= t) return m;
  return null;
}

// the word's layout: pixel size, per-letter widths, and its tight vertical box
let layout = null, layoutKey = null;
function layoutOf(ctx, text, wide, gap) {
  const key = `${text}|${wide.toFixed(0)}`;
  if (layout && layoutKey === key) return layout;
  const letters = [...text];
  ctx.font = `100px ${FACE}`;
  const w100 = letters.map((l) => ctx.measureText(l).width);
  const n100 = w100.reduce((a, b) => a + b, 0) + gap * 100 * (letters.length - 1);
  const px = Math.min((wide / n100) * 100, 640);
  ctx.font = `${px}px ${FACE}`;
  ctx.textBaseline = "alphabetic";
  ctx.textAlign = "left";
  const widths = letters.map((l) => ctx.measureText(l).width);
  const natural = widths.reduce((a, b) => a + b, 0) + gap * px * (letters.length - 1);
  const met = ctx.measureText(text);
  let asc = met.actualBoundingBoxAscent;
  let desc = met.actualBoundingBoxDescent;
  // the face has no descenders; only fall back when the font was not ready
  if (!isFinite(asc) || asc <= 0) { asc = px * 0.72; desc = px * 0.2; }
  if (!isFinite(desc) || desc < 0) desc = 0;
  layout = { letters, widths, natural, px, asc, desc, boxH: asc + desc, gapE: gap * px };
  layoutKey = key;
  return layout;
}

// the word's mask: white letterforms on transparent, cached per word
let mask = null, maskKey = null;
function maskOf(text, L) {
  const key = text;
  if (mask && maskKey === key) return mask;
  const { letters, widths, px, asc, boxH, natural, gapE } = L;
  mask = (typeof OffscreenCanvas === "function" ? new OffscreenCanvas(natural, boxH) : Object.assign(document.createElement("canvas"), { width: natural, height: boxH }));
  const m = mask.getContext("2d");
  m.clearRect(0, 0, natural, boxH);
  m.font = `${px}px ${FACE}`;
  m.textBaseline = "alphabetic";
  m.textAlign = "left";
  m.fillStyle = "#fff";
  let x = 0;
  for (let i = 0; i < letters.length; i++) { m.fillText(letters[i], x, asc); x += widths[i] + gapE; }
  maskKey = key;
  return mask;
}

let barsCanvas = null;

export default {
  name: "dead-stamp-countdown",
  about: "a countdown of bars in the face: inside the word's own strokes a stack of bars counts the bars left to the drop, the top bar thinning as each passes and light sweeping down; the drop lights the word solid",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const barLen = beat * (r.beats_per_bar || 4);
    const text = word();

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2, cy = h / 2;
    const wide = w * 0.82;
    const gap = 0.06;
    const L = layoutOf(ctx, text, wide, gap);
    const { letters, widths, natural, px, asc, desc, boxH, gapE } = L;
    const nd = nextDrop(r, t);
    const dropFlash = d && d.age < 0.4 * barLen ? 1 : 0;
    const strike = Math.pow(1 - c.phase, 3);

    // the word outline (the face), faint, its baseline centred
    const yBase = cy + (asc - desc) / 2;
    const startX = cx - natural / 2;
    ctx.font = `${px}px ${FACE}`;
    ctx.textBaseline = "alphabetic";
    ctx.textAlign = "left";
    ctx.lineJoin = "round";
    ctx.strokeStyle = `rgba(255,252,246,${0.32 + 0.2 * c.full + 0.16 * strike})`;
    ctx.lineWidth = Math.max(1, h * 0.0026);
    let ox = startX;
    for (let i = 0; i < letters.length; i++) { ctx.strokeText(letters[i], ox, yBase); ox += widths[i] + gapE; }

    // the bars, masked into the word (the bars canvas is reused across frames)
    const m = maskOf(text, L);
    if (!barsCanvas || barsCanvas.width !== natural || barsCanvas.height !== boxH) {
      barsCanvas = (typeof OffscreenCanvas === "function" ? new OffscreenCanvas(natural, boxH) : Object.assign(document.createElement("canvas"), { width: natural, height: boxH }));
    }
    const bars = barsCanvas;
    const b = bars.getContext("2d");
    b.setTransform(1, 0, 0, 1, 0, 0);
    b.globalCompositeOperation = "source-over";
    b.clearRect(0, 0, natural, boxH);

    const N = 16;
    const slot = boxH / N;
    // the countdown drains continuously: the top bar thins as the bar passes
    const remaining = nd ? (nd.t - t) / barLen : 16;
    const lit = dropFlash ? N : Math.max(0, remaining);
    const fullBars = Math.floor(lit);
    const frac = lit - fullBars;
    // light sweeps down through the bars as they drain, so it is never still
    const sweep = ((t * boxH * 0.22) % (boxH + 40)) - 20;
    const grad = b.createLinearGradient(0, 0, 0, boxH);
    for (let s = 0; s <= 8; s++) {
      const y = (s / 8) * boxH;
      const a = 0.5 + 0.5 * Math.exp(-Math.pow((y - sweep) / (boxH * 0.16), 2));
      grad.addColorStop(s / 8, `rgba(255,255,255,${a.toFixed(3)})`);
    }
    b.fillStyle = grad;
    for (let i = 0; i < fullBars; i++) {
      b.fillRect(0, boxH - (i + 1) * slot, natural, slot * 0.66);
    }
    if (frac > 0 && fullBars < N) {
      b.fillRect(0, boxH - (fullBars + 1) * slot, natural, slot * 0.66 * frac);
    }
    b.globalCompositeOperation = "destination-in";
    b.drawImage(m, 0, 0);

    ctx.globalAlpha = 0.86 + 0.14 * strike;
    ctx.drawImage(bars, startX, yBase - asc, natural, boxH);
    ctx.globalAlpha = 1;
  },
};
