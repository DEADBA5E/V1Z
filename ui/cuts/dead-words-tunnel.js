// dead-words-tunnel — the word as a tunnel of copies: it recedes into itself.
//
// The word stands at the mouth of a one-point-perspective tunnel; behind it
// the same word repeats, each copy a fixed fraction of the last, receding to
// a vanishing point until it is too small to see. The copies are drawn as
// outlines, so the scene shows through the whole tunnel. The bass sets how
// fast the copies shrink, the mids how deep the tunnel runs, and a drop
// pushes you down it — the copies pull away and settle back.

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
  name: "dead-words-tunnel",
  about: "the word receding into itself, copy after smaller copy to a vanishing point: the bass sets the shrink, the mids the depth, a drop pushes you down the tunnel",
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

    const front = fit(ctx, text, w * 0.8, h * 0.42);
    const strike = Math.pow(1 - c.phase, 2);

    // how far each copy shrinks: the bass compresses the steps, the mids add depth
    let ratio = 0.52 + 0.20 * c.low;
    const depth = 5 + Math.round(c.mid * 6);
    if (d && d.age < 2 * beat) ratio *= 1 - 0.35 * Math.pow(1 - d.age / (2 * beat), 2);

    ctx.lineJoin = "round";
    ctx.textBaseline = "middle";
    ctx.textAlign = "center";
    // deepest first, so the front word sits on top; each copy fainter and
    // thinner as it recedes, so the mouth reads as a tunnel of outlines
    let scale = 1;
    for (let k = depth; k >= 1; k--) {
      scale *= ratio;
      const fade = Math.pow(k / depth, 1.3);
      const a = 0.42 * fade * (0.65 + 0.35 * c.full);
      ctx.font = `${front * scale}px ${FACE}`;
      ctx.strokeStyle = `rgba(255,250,242,${a.toFixed(3)})`;
      ctx.lineWidth = Math.max(0.6, front * 0.016 * scale);
      ctx.strokeText(text, cx, cy);
    }

    // the mouth of the tunnel
    ctx.font = `${front}px ${FACE}`;
    ctx.fillStyle = `rgba(255,253,248,${0.82 + 0.18 * strike})`;
    ctx.fillText(text, cx, cy);
  },
};
