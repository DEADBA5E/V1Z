// dead-words-beat — the word spelled a letter a beat.
//
// The word holds in the SAYLESS face, but one letter a beat is struck: the
// strike sweeps left to right, each letter landing a little large and bright
// and settling as the next is hit, so the word is spelled out over and over
// against the track. A drop clears it and the letters fly in from wide
// tracking and lock, all at once. Light on nothing: only the letters are
// drawn, and through the stencil's own gaps the scene shows.

const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';
const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();

// letter widths at 100 px, measured once per word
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
  return { beat: b, phase };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// The word's letters laid out to fill `wide` at tracking `gap`, centred on (cx, cy).
function layout(ctx, text, cx, cy, wide, high, gap) {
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
  name: "dead-words-beat",
  about: "the word spelled a letter a beat: the strike sweeps left to right, each letter landing and settling; a drop flies the letters in from wide tracking",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();
    ctx.clearRect(0, 0, w, h);

    // a drop clears the word and the letters fly in from wide tracking
    const fly = d && d.age < 4 * beat ? Math.pow(1 - d.age / (4 * beat), 3) : 0;
    const gap = 0.06 + 1.4 * fly;
    const wide = w * 0.84;
    const high = h * 0.36;
    const cx = w / 2, cy = h / 2;

    const letters = layout(ctx, text, cx, cy, wide, high, gap);
    const glyphs = letters.filter((l) => l.ch !== " ");
    const n = Math.max(1, glyphs.length);

    ctx.lineJoin = "round";
    let gi = 0;
    for (let i = 0; i < letters.length; i++) {
      const l = letters[i];
      if (l.ch === " ") continue;
      // how many beats since this letter was the struck one
      const since = ((c.beat - gi) % n + n) % n;
      gi++;
      const struck = since === 0;
      const settle = Math.pow(1 - c.phase, 3);
      const grow = struck ? 1 + 0.16 * settle : 1;
      const alpha = struck ? 0.6 + 0.4 * settle : 0.78;
      const size = l.size * grow * (1 - 0.05 * fly);

      // the struck letter leaves a faint echo that drops away
      if (struck) {
        ctx.strokeStyle = `rgba(255,252,246,${0.30 * settle})`;
        ctx.lineWidth = Math.max(1, l.size * 0.02);
        ctx.font = `${size * 1.12}px ${FACE}`;
        ctx.strokeText(l.ch, l.x, cy + (1 - c.phase) * l.size * 0.06);
      }

      ctx.fillStyle = `rgba(255,252,246,${alpha})`;
      ctx.font = `${size}px ${FACE}`;
      ctx.fillText(l.ch, l.x, cy);
    }
  },
};
