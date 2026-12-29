// dead-stamp-emboss — the word as a blind emboss, read by raking light.
//
// Nothing is inked: the word is pressed into the surface, and you read it
// only by the light raking across it — a bright edge on the side the light
// comes from, the rest of the mark a faint relief. The light slowly circles,
// so the letters turn bright on one side and then the other; the bands carry
// the light, a beat makes it glint, a drop rakes it hard across the whole
// word. Light on nothing: the scene shows through all but the thin edges.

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

// the word's relief, cached per word and box
let mask = null, maskKey = null;
function relief(text, wide, high, gap) {
  const key = `${text}|${wide.toFixed(0)}|${high.toFixed(0)}`;
  if (mask && maskKey === key) return mask;
  mask = (typeof OffscreenCanvas === "function" ? new OffscreenCanvas(wide, high) : Object.assign(document.createElement("canvas"), { width: wide, height: high }));
  const m = mask.getContext("2d");
  m.clearRect(0, 0, wide, high);
  m.font = `100px ${FACE}`;
  const letters = [...text];
  const widths = letters.map((l) => m.measureText(l).width);
  const natural = widths.reduce((a, b) => a + b, 0) + gap * 100 * (letters.length - 1);
  const px = Math.min((wide / natural) * 100, high);
  m.font = `${px}px ${FACE}`;
  m.textBaseline = "middle";
  m.textAlign = "left";
  m.fillStyle = "#fff";
  const k = px / 100;
  let x = (wide - natural * k) / 2;
  for (let i = 0; i < letters.length; i++) { m.fillText(letters[i], x, high / 2); x += (widths[i] + gap * 100) * k; }
  maskKey = key;
  return mask;
}

let edge = null;
function edgeCanvas(wide, high) {
  if (edge) return edge;
  edge = (typeof OffscreenCanvas === "function" ? new OffscreenCanvas(wide, high) : Object.assign(document.createElement("canvas"), { width: wide, height: high }));
  return edge;
}

export default {
  name: "dead-stamp-emboss",
  about: "the word as a blind emboss: pressed into the surface and read only by a raking light that circles it — a bright edge on the lit side, the rest a faint relief; a drop rakes the light hard across",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2, cy = h / 2;
    const wide = w * 0.8, high = h * 0.42;
    const gap = 0.05;
    const m = relief(text, wide, high, gap);

    // the light circles slowly, carried by the bands
    const strike = Math.pow(1 - c.phase, 3);
    const theta = t * 0.22 + c.mid * 1.4;
    const dist = Math.max(2, wide * 0.006) * (1 + 0.5 * c.full);
    const ox = Math.cos(theta) * dist;
    const oy = Math.sin(theta) * dist;
    const dropIn = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;
    const dist2 = dist * (1 + 2.2 * dropIn);

    // the highlight edge: the relief, minus a copy raked toward the light
    const e = edgeCanvas(wide, high);
    const ec = e.getContext("2d");
    ec.clearRect(0, 0, wide, high);
    ec.drawImage(m, 0, 0);
    ec.globalCompositeOperation = "destination-out";
    ec.drawImage(m, ox * (1 + 2.2 * dropIn), oy * (1 + 2.2 * dropIn));
    ec.globalCompositeOperation = "source-over";

    // the faint relief face
    ctx.globalAlpha = 0.16 + 0.1 * c.full;
    ctx.drawImage(m, cx - wide / 2, cy - high / 2, wide, high);

    // the raking edge, bright where the light falls
    ctx.globalCompositeOperation = "lighter";
    ctx.globalAlpha = Math.min(1, 0.5 + 0.35 * c.full + 0.25 * strike + 0.3 * dropIn);
    ctx.drawImage(e, cx - wide / 2, cy - high / 2, wide, high);
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = "source-over";
  },
};
