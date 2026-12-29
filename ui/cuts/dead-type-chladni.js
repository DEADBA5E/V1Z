// dead-type-chladni — the word in nodal light on a vibrating plate.
//
// A square plate driven at a resonance stands in a Chladni eigenmode
//   u(x,y) = cos(mπx)·cos(nπy) ± cos(nπx)·cos(mπy)
// and powder shaken on it runs to the nodal lines, where the plate never
// moves. Here the powder is light, and it runs to where the word is: the
// plate's nodal set is sampled over the word's own letterforms, so the
// vibration draws the word in standing-wave lines. Each drop retunes the
// plate to the next mode pair (m,n) and the lines re-form; the lows drive
// the plate harder and sharpen the nodes, the highs scatter a faint dust of
// antinodal light. Light on nothing: only the vibration is drawn, the scene
// shows through the plate's dead air.

const TAU = Math.PI * 2;
const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';
const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();

// --- the reading's beat clock, inlined ---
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

// The plate's modes the cut visits, low orders first: the ones a real plate
// sings at as it is bowed up the harmonic series. (m, n) with m ≠ n so the
// two terms interfere into a figure.
const MODES = [[1, 2], [2, 3], [1, 3], [2, 5], [3, 4], [1, 4], [3, 5], [2, 7], [4, 5], [1, 6]];

// offscreen: the word mask + the lit plate, rebuilt only when the word or the
// size changes; the per-frame work is one putImageData + one drawImage
const LW = 320, LH = 180;                 // the plate's working resolution
let mask = null, maskFor = "", maskW = 0, maskH = 0;
let plate = null, plateCtx = null, platePix = null;

function wordMask(text) {
  if (mask && maskFor === text) return mask;
  const cv = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(LW, LH) : Object.assign(document.createElement("canvas"), { width: LW, height: LH });
  const c = cv.getContext("2d", { willReadFrequently: true });
  const px = Math.min(LH * 0.86, (LW * 0.92) / Math.max(1, text.length * 0.60));
  c.font = `${px}px ${FACE}`;
  c.textAlign = "center";
  c.textBaseline = "middle";
  c.fillStyle = "#fff";
  c.fillText(text, LW / 2, LH / 2);
  mask = c.getImageData(0, 0, LW, LH).data;
  maskFor = text;
  return mask;
}

export default {
  name: "dead-type-chladni",
  about: "the word drawn in Chladni nodal lines: a plate retuned to a new eigenmode on every drop, the lows drive it harder, the highs scatter antinodal dust",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const text = word();
    ctx.clearRect(0, 0, w, h);

    const M = wordMask(text);
    if (!plate) {
      plate = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(LW, LH) : Object.assign(document.createElement("canvas"), { width: LW, height: LH });
      plateCtx = plate.getContext("2d");
      platePix = plateCtx.createImageData(LW, LH);
    }

    // the mode: a drop retunes the plate; between drops it holds its figure
    const d = lastDrop(r, t);
    const bar = 4 * (60 / r.bpm);
    const modeIx = d ? Math.floor(d.t / (4 * bar)) : -1;   // retuned at each drop
    const [m, n] = MODES[((modeIx % MODES.length) + MODES.length) % MODES.length];
    // drive amplitude follows the lows; a drop is the bow striking
    const strike = d ? Math.exp(-d.age * 2.2) : 0;
    const drive = 0.35 + 0.65 * c.low + strike;
    // the nodal linewidth thins as the plate is driven harder, but never past
    // reading: the word has to hold from across the room
    const nodal = Math.max(0.16, 0.42 - 0.22 * drive);
    const breathe = 0.82 + 0.18 * Math.sin(TAU * c.phase);   // a slow breath on the beat
    const dust = c.high * 0.5;

    const px = platePix.data;
    // the cosine field is separable: the row and column factors are each
    // computed once per frame, then the per-pixel work is two multiplies
    const cxm = new Float32Array(LW), cxn = new Float32Array(LW);
    for (let gx = 0; gx < LW; gx++) {
      const x = (gx + 0.5) / LW;
      cxm[gx] = Math.cos(m * Math.PI * x);
      cxn[gx] = Math.cos(n * Math.PI * x);
    }
    const cym = new Float32Array(LH), cyn = new Float32Array(LH);
    for (let gy = 0; gy < LH; gy++) {
      const y = (gy + 0.5) / LH;
      cym[gy] = Math.cos(m * Math.PI * y);
      cyn[gy] = Math.cos(n * Math.PI * y);
    }
    let o = 0;
    for (let gy = 0; gy < LH; gy++) {
      const cyN = cyn[gy], cyM = cym[gy];
      for (let gx = 0; gx < LW; gx++, o += 4) {
        const msk = M[o + 3];
        if (msk < 40) { px[o + 3] = 0; continue; }          // off the word: nothing
        const u = cxm[gx] * cyN + cxn[gx] * cyM;
        const au = Math.abs(u) * 0.5;                       // 0 at the nodes
        const edge = au / nodal;
        // the letterform carries a faint body so the word reads, and the
        // vibration's bright nodal filaments lie on it
        let a = (msk / 255) * 0.28;
        if (edge < 1) {
          a += (1 - edge) * (0.6 + 0.4 * drive) * breathe;
        } else if (dust > 0.02 && ((gx * 7 + gy * 13 + c.beat) % 11) === 0) {
          a += dust * 0.3;
        }
        px[o] = 255; px[o + 1] = 250; px[o + 2] = 242;
        px[o + 3] = 255 * (a > 1 ? 1 : a);
      }
    }
    plateCtx.putImageData(platePix, 0, 0);

    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(plate, 0, 0, w, h);
  },
};
