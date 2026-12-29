// dead-word — the word, in the SAYLESS face, struck by the kick.
//
// One line of type across the middle of the frame, cut through by the
// stencil's own bridges. Every beat it lands a little large and settles;
// between beats a thin outline of it drifts outward and fades, so the word
// leaves an echo. On a drop the letters fly in from wide tracking and lock.
// Light on nothing: only the letters are drawn, the scene shows everywhere
// else and through the stencil's gaps.
//
// The word is the tracker's CUT TEXT (globalThis.CUT_TEXT; SAYLESS when unset)
// and the face is "Stencil Gothic", which the page loads before a frame.

const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();
const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';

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

// The word set to fill `wide` pixels at tracking `gap` (in ems), centred on (cx, cy).
function set(ctx, text, cx, cy, wide, high, gap, paint) {
  ctx.font = `100px ${FACE}`;
  const letters = [...text];
  const widths = letters.map((l) => ctx.measureText(l).width);
  const natural = widths.reduce((a, b) => a + b, 0) + gap * 100 * (letters.length - 1);
  const px = Math.min((wide / natural) * 100, high);
  ctx.font = `${px}px ${FACE}`;
  ctx.textBaseline = "middle";
  ctx.textAlign = "left";
  const k = px / 100;
  let x = cx - (natural * k) / 2;
  for (let i = 0; i < letters.length; i++) {
    paint(letters[i], x, cy);
    x += (widths[i] + gap * 100) * k;
  }
}

export default {
  name: "dead-word",
  about: "the tracker's word in the SAYLESS face: it lands on every beat and leaves an echo; a drop flies the letters in",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();
    ctx.clearRect(0, 0, w, h);

    const strike = Math.pow(1 - c.phase, 3);
    // a drop: the letters start far apart and close over a bar
    const fly = d && d.age < 4 * beat ? Math.pow(1 - d.age / (4 * beat), 3) : 0;
    const gap = 0.06 + 1.6 * fly;
    const wide = w * 0.82 * (1 + 0.035 * strike);
    const high = h * 0.34;
    const cx = w / 2, cy = h / 2;

    // the echo: the last beat's outline, widening and fading
    ctx.lineJoin = "round";
    for (let k = 1; k <= 3; k++) {
      const a = (c.phase + k - 1) / 3;
      ctx.strokeStyle = `rgba(255,250,244,${0.34 * (1 - a) * (1 - fly)})`;
      ctx.lineWidth = Math.max(1, h * 0.0022);
      set(ctx, text, cx, cy, w * 0.82 * (1 + 0.16 * a), high * (1 + 0.16 * a), gap, (l, x, y) => ctx.strokeText(l, x, y));
    }

    // the word itself
    ctx.fillStyle = `rgba(255,252,246,${0.72 + 0.28 * strike})`;
    set(ctx, text, cx, cy, wide, high, gap, (l, x, y) => ctx.fillText(l, x, y));
  },
};
