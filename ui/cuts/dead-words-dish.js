// dead-words-dish — the word as a dish of Gray–Scott reaction–diffusion.
//
// Two chemicals (u and v) react and diffuse inside the letters alone: v turns
// u into more v, u feeds v, and from noise the dish organises itself into
// spots and stripes that never settle. The letter itself glows faintly so the
// word always reads, and the self-organised spots burn bright inside it, the
// field of them living and moving in the letter's shape. The lows feed and
// speed the reaction; a drop throws the dish back to noise.

const DU = 0.16, DV = 0.08;   // diffusion of u and v
const RATE = 42;              // steps a second at rest
const RATE_LOW = 26;          // and what the lows add
const BASE = 0.30;            // the word's own glow, so it always reads

let u = new Float32Array(0), v = new Float32Array(0);
let u2 = new Float32Array(0), v2 = new Float32Array(0);
let mask = new Uint8Array(0), grid = null, pixels = null, gw = 0, gh = 0;
let bmp = null, bmpFor = "";
let last = -1, owed = 0, seededFor = -1, maskFor = "";

const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';
const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();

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

function dropAt(r, t) {
  let n = -1;
  const ms = (r && r.moments) || [];
  for (let i = 0; i < ms.length; i++) { if (ms[i].t > t) break; if (ms[i].kind === "drop") n = i; }
  return n;
}

// The dish's shape: the word as a crisp bitmap for the glow, and a grid of
// cells (which sit inside a letter) for the reaction, both once per word.
function ensure(text) {
  if (maskFor === text) return;
  const ref = 240;
  const cv = document.createElement("canvas");
  const c = cv.getContext("2d");
  c.font = `${ref}px ${FACE}`;
  const tw = Math.ceil(c.measureText(text).width) || 1;
  const th = Math.ceil(ref * 1.35);
  cv.width = tw; cv.height = th;
  c.font = `${ref}px ${FACE}`;
  c.textBaseline = "alphabetic";
  c.textAlign = "left";
  c.fillStyle = "#fff";
  c.fillText(text, 0, ref * 0.88);
  bmp = cv; bmpFor = text;
  const d = c.getImageData(0, 0, tw, th).data;

  // the reaction grid: one cell ≈ 7px at the reference scale (≈44 rows tall),
  // so the letters read at a fine chemical grain for any word length
  const cell = Math.max(5, Math.round(ref / 44));
  gh = Math.ceil(th / cell);
  gw = Math.max(56, Math.ceil(tw / cell));
  const n = gw * gh;
  const nm = new Uint8Array(n);
  for (let gy = 0; gy < gh; gy++) for (let gx = 0; gx < gw; gx++) {
    const y0 = gy * cell, y1 = Math.min(th, y0 + cell);
    const x0 = gx * cell, x1 = Math.min(tw, x0 + cell);
    let hit = 0, tot = 0;
    for (let y = y0; y < y1; y += 2) for (let x = x0; x < x1; x += 2) {
      tot++;
      if (d[(y * tw + x) * 4 + 3] > 128) hit++;
    }
    nm[gy * gw + gx] = hit > tot * 0.22 ? 1 : 0;
  }
  mask = nm; u = new Float32Array(n); v = new Float32Array(n);
  u2 = new Float32Array(n); v2 = new Float32Array(n);
  maskFor = text;
}

function seed(n) {
  let s = (0x9e3779b9 ^ (n * 2654435761)) >>> 0;
  const next = () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
  for (let i = 0; i < gw * gh; i++) {
    u[i] = mask[i] ? 1 : 0;
    v[i] = mask[i] && next() < 0.04 ? 0.5 : 0;
  }
}

function step(k, f, kk) {
  for (let y = 0; y < gh; y++) for (let x = 0; x < gw; x++) {
    const i = y * gw + x;
    if (!mask[i]) { u2[i] = 0; v2[i] = 0; continue; }
    const at = (xx, yy) => (xx >= 0 && xx < gw && yy >= 0 && yy < gh && mask[yy * gw + xx]) ? yy * gw + xx : i;
    const su = 0.2 * (u[at(x - 1, y)] + u[at(x + 1, y)] + u[at(x, y - 1)] + u[at(x, y + 1)]) + 0.05 * (u[at(x - 1, y - 1)] + u[at(x + 1, y - 1)] + u[at(x - 1, y + 1)] + u[at(x + 1, y + 1)]);
    const sv = 0.2 * (v[at(x - 1, y)] + v[at(x + 1, y)] + v[at(x, y - 1)] + v[at(x, y + 1)]) + 0.05 * (v[at(x - 1, y - 1)] + v[at(x + 1, y - 1)] + v[at(x - 1, y + 1)] + v[at(x + 1, y + 1)]);
    const lapU = su - u[i], lapV = sv - v[i];
    const uvv = u[i] * v[i] * v[i];
    let nu = u[i] + DU * lapU - uvv + f * (1 - u[i]);
    let nv = v[i] + DV * lapV + uvv - (f + kk) * v[i];
    u2[i] = nu < 0 ? 0 : nu > 1 ? 1 : nu;
    v2[i] = nv < 0 ? 0 : nv > 1 ? 1 : nv;
  }
  [u, u2] = [u2, u]; [v, v2] = [v2, v];
}

export default {
  name: "dead-words-dish",
  about: "the word as a dish of Gray–Scott reaction–diffusion: spots and stripes self-organise inside the letters, the lows feed and speed it, a drop throws it back to noise",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const drop = dropAt(r, t);
    const text = word();
    ctx.clearRect(0, 0, w, h);

    ensure(text);
    const key = `${text}:${drop}`;
    if (last < 0 || t < last || t - last > 2 || seededFor !== key) {
      const fresh = last < 0 || t < last || t - last > 2;
      seed(drop + 1);
      seededFor = key;
      // a fresh dish is run in so even a first frame already shows spots; a
      // drop (or a changed word) is shown as noise and left to develop
      owed = 0;
      if (fresh) for (let s = 0; s < 800; s++) step(1, 0.048, 0.062);
    } else {
      owed += (t - last) * (RATE + RATE_LOW * c.low);
    }
    last = t;
    const feed = 0.044 + 0.008 * c.low;
    const kill = 0.062 + 0.004 * c.mid;
    let n = Math.min(owed | 0, owed > 30 ? 60 : 6);
    owed = Math.min(owed - n, 1);
    while (n-- > 0) step(1, feed, kill);

    // the word's box on screen, its aspect from the dish grid (cells stay square)
    const targetW = w * 0.84, targetH = h * 0.44;
    const sc = Math.min(targetW / gw, targetH / gh);
    const dw = gw * sc, dh = gh * sc;
    const ox = w / 2 - dw / 2, oy = h / 2 - dh / 2;

    // the word's own glow: crisp, faint, so it always reads
    ctx.globalAlpha = BASE;
    ctx.drawImage(bmp, ox, oy, dw, dh);
    ctx.globalAlpha = 1;

    // the reaction's v field, bright where the spots have organised
    if (!grid || grid.width !== gw || grid.height !== gh) {
      grid = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(gw, gh) : Object.assign(document.createElement("canvas"), { width: gw, height: gh });
      pixels = grid.getContext("2d").createImageData(gw, gh);
    }
    const px = pixels.data;
    for (let i = 0, o = 0; i < gw * gh; i++, o += 4) {
      const a = mask[i] ? Math.min(1, v[i] * 1.9) : 0;
      px[o] = 255; px[o + 1] = 251; px[o + 2] = 244;
      px[o + 3] = 255 * a;
    }
    grid.getContext("2d").putImageData(pixels, 0, 0);
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(grid, ox, oy, dw, dh);
  },
};
