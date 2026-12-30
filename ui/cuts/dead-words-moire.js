// dead-words-moire — the word etched with a moiré grating.
//
// The word stands bright in the SAYLESS face, and two fine gratings — nearly
// the same pitch, one a shade off — are etched out of it, so the letters are
// ruled with a mesh whose two periods beat into broad dark-and-bright fringes
// that sweep through the word as the gratings drift against each other. The
// bass sets the two pitches apart (the fringe width), the mids turn the
// gratings, the highs carry their drift. A drop shears the gratings hard and
// the fringes flood through. Light on nothing: the bright word, its moiré
// mesh showing the scene through the etched lines.

const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';
const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();
const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  let lo = 0, hi = beats.length;
  while (lo < hi) { const m = (lo + hi) >> 1; if (beats[m] <= t) lo = m + 1; else hi = m; }
  const b = lo - 1;
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

function fit(ctx, text, maxW, maxH) {
  ctx.textBaseline = "middle";
  ctx.textAlign = "center";
  let px = 100;
  ctx.font = `${px}px ${FACE}`;
  px = Math.min((px * maxW) / ctx.measureText(text).width, maxH);
  ctx.font = `${px}px ${FACE}`;
  return px;
}

// The word's silhouette, white on nothing, once per word and size.
let maskFor = null, mask = null;
function maskOf(text, w, h) {
  const key = `${text}|${w}|${h}`;
  if (maskFor === key && mask) return mask;
  const cv = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(w, h) : Object.assign(document.createElement("canvas"), { width: w, height: h });
  const c = cv.getContext("2d");
  fit(c, text, w * 0.84, h * 0.4);
  c.fillStyle = "#fff";
  c.fillText(text, w / 2, h / 2);
  maskFor = key;
  mask = cv;
  return cv;
}

// A family of parallel lines at `angle` (their own direction), period `period`,
// shifted `phase` along their normal. One batched path.
function grating(ctx, w, h, angle, period, phase) {
  const nx = -Math.sin(angle), ny = Math.cos(angle);
  const R = Math.hypot(w, h);
  let lo = Infinity, hi = -Infinity;
  for (const [x, y] of [[0, 0], [w, 0], [0, h], [w, h]]) { const p = x * nx + y * ny; if (p < lo) lo = p; if (p > hi) hi = p; }
  const dx = -ny, dy = nx;
  ctx.beginPath();
  for (let s = Math.ceil((lo - phase) / period) * period + phase; s <= hi; s += period) {
    const px = nx * s, py = ny * s;
    ctx.moveTo(px - dx * R, py - dy * R);
    ctx.lineTo(px + dx * R, py + dy * R);
  }
  ctx.stroke();
}

export default {
  name: "dead-words-moire",
  about: "the word etched with a moiré grating: two near-equal gratings ruled out of the letters beat into broad fringes the music sweeps through them",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();
    ctx.clearRect(0, 0, w, h);

    // two gratings, one a shade coarser, both turned and drifting
    const p1 = 9 + 5 * c.low;
    const p2 = p1 * (1 + 0.05 + 0.06 * c.low);
    const turn = 0.5 + (c.mid - 0.5) * 1.2;
    const drift = t * (0.4 + 1.1 * c.high);
    let shear = 0;
    if (d && d.age < 2 * beat) shear = 4 * Math.pow(1 - d.age / (2 * beat), 2);

    // the word, bright, then the two gratings etched out of it: their two
    // fine meshes beat into broad moiré fringes that the drift sweeps through
    const m = maskOf(text, w, h);
    ctx.drawImage(m, 0, 0);
    ctx.globalCompositeOperation = "destination-out";
    ctx.lineCap = "butt";
    ctx.strokeStyle = "rgba(0,0,0,1)";
    ctx.lineWidth = Math.max(1, p1 * 0.32);
    grating(ctx, w, h, turn, p1, drift);
    grating(ctx, w, h, turn + 0.16 + 0.08 * c.mid, p2, drift * 0.96 + shear * 5);
    ctx.globalCompositeOperation = "source-over";
  },
};
