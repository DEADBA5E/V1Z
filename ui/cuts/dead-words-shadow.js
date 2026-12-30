// dead-words-shadow — the word under a swinging light: its shadows turn.
//
// The word stands bright in the SAYLESS face while a light swings round it,
// so a fan of hard-edged shadows trails away from it, the shadow's reach
// stretched by the bass and its direction carried by the mids. A drop swings
// the light a full turn and back. Light on nothing: the word and its shadows
// are all that is drawn.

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

export default {
  name: "dead-words-shadow",
  about: "the word under a swinging light: a fan of hard shadows trails from it, the bass stretches the reach and the mids turn it; a drop swings the light full round",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();
    const cx = w / 2, cy = h / 2;
    ctx.clearRect(0, 0, w, h);

    fit(ctx, text, w * 0.8, h * 0.4);

    // the light's bearing: a slow swing carried by the mids
    let ang = t * 0.5 + (c.mid - 0.5) * 1.4;
    if (d && d.age < 2 * beat) ang += Math.sin((d.age / (2 * beat)) * TAU * 2) * 3;

    const dx = Math.cos(ang), dy = Math.sin(ang);
    const reach = h * 0.22 * (0.4 + c.low * 1.3);
    const strike = Math.pow(1 - c.phase, 2);

    // the fan of shadows: further copies longer, fainter
    const N = 6;
    for (let k = N; k >= 1; k--) {
      const off = reach * (k / N);
      const a = 0.5 * (1 - k / N) * (0.55 + 0.45 * c.full);
      ctx.fillStyle = `rgba(255,248,238,${a.toFixed(3)})`;
      ctx.fillText(text, cx + dx * off, cy + dy * off);
    }

    // the sign itself, bright, struck by the beat
    ctx.fillStyle = `rgba(255,253,248,${0.82 + 0.18 * strike})`;
    ctx.fillText(text, cx, cy);
  },
};
