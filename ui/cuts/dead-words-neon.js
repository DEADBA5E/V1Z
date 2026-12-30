// dead-words-neon — the word as a failing neon sign.
//
// Each letter is a neon tube: a bright core inside a faint halo of gas. The
// tubes buzz and waver with the highs and, one by one, a tube cuts out — a
// letter goes dark for a moment, then relights — so the sign never quite
// settles. A drop makes the whole sign sputter and come back. Light on
// nothing: only the glowing tubes are drawn, the scene shows everywhere else.

const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';
const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();
const TAU = Math.PI * 2;

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

const measure = (() => { const cv = document.createElement("canvas"); const c = cv.getContext("2d"); c.font = `100px ${FACE}`; return c; })();
let wFor = "", wCache = null;
function widths(text) {
  if (wFor === text && wCache) return wCache;
  wCache = [...text].map((l) => measure.measureText(l).width);
  wFor = text;
  return wCache;
}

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
    out.push({ ch: chars[i], x, size: px });
    x += (ws[i] + gap * 100) * k;
  }
  return out;
}

export default {
  name: "dead-words-neon",
  about: "a failing neon sign: each tube buzzes with the highs and one by one a letter cuts out and relights; a drop makes the sign sputter back",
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
    const letters = layout(ctx, text, cx, cy, w * 0.84, h * 0.4, 0.05);

    // a drop sputters the sign: every tube jumps fast, then steadies
    const sputter = d && d.age < 2 * beat ? Math.pow(1 - d.age / (2 * beat), 2) : 0;

    ctx.lineJoin = "round";
    // the halo of gas, then the bright tube
    for (let i = 0; i < letters.length; i++) {
      const l = letters[i];
      if (l.ch === " ") continue;
      const s = hash(i + 1);
      const buzz = Math.sin(t * (4 + c.high * 10) + s * 11) * Math.sin(t * (3.5 + s * 3) + s * 53);
      const drop = Math.sin(t * 0.6 + s * 23) > 0.84 + c.high * 0.08;
      const on = drop ? 0.06 : Math.max(0.12, 0.62 + 0.38 * buzz * (1 + sputter));
      const jitter = (1 + 0.02 * buzz) * (1 + 0.04 * sputter);

      ctx.font = `${l.size * jitter}px ${FACE}`;
      ctx.strokeStyle = `rgba(255,246,236,${(0.05 * on).toFixed(3)})`;
      ctx.lineWidth = l.size * 0.16;
      ctx.strokeText(l.ch, l.x, cy);
      ctx.strokeStyle = `rgba(255,252,248,${(0.85 * on).toFixed(3)})`;
      ctx.lineWidth = l.size * 0.035;
      ctx.strokeText(l.ch, l.x, cy);
    }
  },
};
