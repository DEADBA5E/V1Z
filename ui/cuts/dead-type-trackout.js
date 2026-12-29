// dead-type-trackout — the word tracking out: its letters slide apart and the
// whole line recedes on the build, then slams back together on the drop.
//
// Tracking is the space between letters. Here it is the word's breath: as the
// music builds toward a drop the tracking runs out — the letters spread apart
// and, because the line is held to the frame's width, the word shrinks the way
// a camera pulling back does — and each letter drags a fading trail of the
// positions it just left. On the drop the letters slam shut to one tight word,
// then the breath runs out again. Light on nothing: only the type and its
// trails are drawn, the scene shows between the letters.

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

// the word set to fill `wide` at tracking `gap` (ems), centred on (cx, cy)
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
  name: "dead-type-trackout",
  about: "the word tracks out: letters spread and the line recedes on the build, each dragging a trail; the drop slams them shut to one tight word",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const text = word();
    ctx.clearRect(0, 0, w, h);
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);

    // after a drop the tracking eases back out over two bars, then rides the
    // full band; the kick gives it a little extra shove outward
    const settle = d ? Math.min(1, d.age / (2 * 4 * beat)) : 1;
    const shove = Math.pow(1 - c.phase, 2);
    const build = settle * (0.30 + 0.60 * c.full) + 0.10 * shove;
    const gap = 0.05 + 1.55 * Math.pow(build, 1.4);   // tracking in ems

    const cx = w / 2, cy = h / 2;
    const wide = w * 0.88, high = h * 0.30;

    // the trails: the positions the letters just left, tighter and fainter
    ctx.lineJoin = "round";
    for (let k = 3; k >= 1; k--) {
      const tg = Math.max(0.02, gap - 0.07 * k);
      const a = 0.30 / k * (1 - 0.5 * shove);
      ctx.fillStyle = `rgba(255,250,244,${a.toFixed(3)})`;
      set(ctx, text, cx, cy, wide, high, tg, (l, x, y) => ctx.fillText(l, x, y));
    }

    // the word itself, brighter as the tracking is tighter
    ctx.fillStyle = `rgba(255,252,246,${(0.70 + 0.30 * (1 - build)).toFixed(3)})`;
    set(ctx, text, cx, cy, wide, high, gap, (l, x, y) => ctx.fillText(l, x, y));
  },
};
