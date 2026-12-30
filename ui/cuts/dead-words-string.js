// dead-words-string — the word laid along a string that is the music.
//
// Each letter sits on one vibrating string stretched across the frame; the
// string is driven into a standing wave, the bass picking its mode (how many
// humps), the mids the amplitude, so the letters ride the string and tilt to
// its slope as the wave rolls through them. A drop plucks the string: the
// mode jumps high and the wave rings down. Light on nothing: only the
// letters, riding their string.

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

const measure = (() => { const cv = document.createElement("canvas"); const c = cv.getContext("2d"); c.font = `100px ${FACE}`; return c; })();
let wFor = "", wCache = null;
function widths(text) {
  if (wFor === text && wCache) return wCache;
  wCache = [...text].map((l) => measure.measureText(l).width);
  wFor = text;
  return wCache;
}

function layout(ctx, text, cx, cy, wide, high, gap) {
  ctx.font = `100px ${FACE}`;
  const chars = [...text];
  const ws = widths(text);
  const natural = ws.reduce((a, b) => a + b, 0) + gap * 100 * (chars.length - 1);
  const px = Math.min((wide / natural) * 100, high);
  ctx.font = `${px}px ${FACE}`;
  ctx.textBaseline = "middle";
  ctx.textAlign = "left";
  const k = px / 100;
  let x = cx - (natural * k) / 2;
  const out = [];
  for (let i = 0; i < chars.length; i++) {
    out.push({ ch: chars[i], x, size: px, cw: ws[i] * k });
    x += (ws[i] + gap * 100) * k;
  }
  return out;
}

export default {
  name: "dead-words-string",
  about: "the word riding a vibrating string: the bass picks the standing-wave mode, the mids the amplitude, and each letter tilts to the string's slope; a drop plucks it",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();
    ctx.clearRect(0, 0, w, h);

    const wide = w * 0.84;
    const cx = w / 2, cy = h / 2;
    const letters = layout(ctx, text, cx, cy, wide, h * 0.4, 0.06);
    const x0 = cx - wide / 2, L = wide;

    // the standing wave: the bass picks the mode, the mids the amplitude
    let n = 1 + Math.round(c.low * 3);
    let amp = h * 0.038 * (0.3 + 0.7 * c.mid) * (1 + 0.2 * c.high);
    // a drop plucks: high mode, ringing down
    if (d && d.age < 4 * beat) {
      const k = d.age / (4 * beat);
      n = Math.max(n, 4 + Math.round(3 * Math.pow(1 - k, 1.5)));
      amp += h * 0.1 * Math.pow(1 - k, 2) * Math.cos(TAU * 4 * k);
    }
    const f = n * 0.9; // the mode's frequency
    const ph = Math.cos(TAU * f * t);

    ctx.lineJoin = "round";
    for (const l of letters) {
      if (l.ch === " ") continue;
      const x = l.x - x0;
      const wav = amp * Math.sin((n * Math.PI * x) / L) * ph;
      const slope = amp * (n * Math.PI / L) * Math.cos((n * Math.PI * x) / L) * ph;
      const y = cy + wav;
      ctx.save();
      ctx.translate(l.x, y);
      ctx.rotate(Math.max(-0.45, Math.min(0.45, slope * 0.45)));
      ctx.font = `${l.size}px ${FACE}`;
      ctx.textBaseline = "middle";
      ctx.textAlign = "left";
      ctx.fillStyle = `rgba(255,252,246,${0.6 + 0.4 * Math.abs(ph)})`;
      ctx.fillText(l.ch, 0, 0);
      ctx.restore();
    }
  },
};
