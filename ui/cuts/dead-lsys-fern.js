// dead-lsys-fern — Barnsley's fern, grown point by point by the chaos game.
//
// The fern is the attractor of four affine maps (Barnsley, 1988): the stem
// map (p=0.01), the big self-similar frond map (p=0.85), and the two maps
// that fold a copy onto the left and right pinnae (p=0.07 each). The chaos
// game — hop from a point by a randomly chosen map — fills the attractor in
// leaf by leaf, which is growth: the fern assembles itself over the phrase.
// The kicks land as gusts: each beat rocks the fern on a damped spring and
// hurries the new leaves; the mids set the breeze; the highs brighten the
// growing edge. A drop reseeds the chaos game and the fern grows again,
// mirrored every other drop. Light on nothing: only the leaves are drawn.

// the four maps: [a, b, c, d, e, f, p] with x' = ax+by+e, y' = cx+dy+f
const MAPS = [
  [0, 0, 0, 0.16, 0, 0, 0.01],        // the stem
  [0.85, 0.04, -0.04, 0.85, 0, 1.6, 0.85],   // the frond onto itself
  [0.2, -0.26, 0.23, 0.22, 0, 1.6, 0.07],    // the right pinna
  [-0.15, 0.28, 0.26, 0.24, 0, 0.44, 0.07],  // the left pinna
];
const N = 15000;          // leaves in a full-grown fern
const GROW = 13;          // seconds from spore to full head
const BANDS = 6;          // brightness bands from heart to growing edge

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, bar, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

// the last drop at or before t; the track's start counts as the first sowing
function lastDrop(r, t) {
  let out = { t: 0, n: 0 };
  let n = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = { t: m.t, n }; } }
  return { ...out, age: t - out.t };
}

// a small deterministic PRNG, so any frame can be drawn from scratch
function prng(seed) {
  let s = (seed >>> 0) || 1;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}

let cache = { drop: -1, pts: null };

// the fern's points for one sowing, in the order the chaos game lands them
function grown(drop) {
  if (cache.drop === drop.n) return cache.pts;
  const rnd = prng(0x2545 ^ (drop.n * 7919));
  const pts = new Float32Array(N * 2);
  let x = 0, y = 0;
  for (let i = -20; i < N; i++) {
    const r = rnd();
    const m = r < 0.01 ? MAPS[0] : r < 0.86 ? MAPS[1] : r < 0.93 ? MAPS[2] : MAPS[3];
    const nx = m[0] * x + m[1] * y + m[4], ny = m[2] * x + m[3] * y + m[5];
    x = nx; y = ny;
    if (i >= 0) { pts[2 * i] = x; pts[2 * i + 1] = y; }
  }
  cache = { drop: drop.n, pts };
  return pts;
}

// the fern on its spring: the breeze from the mids, a damped rock from each kick
function sway(r, c, t) {
  let impulse = 0;
  for (let b = Math.max(0, c.beat - 5); b <= c.beat; b++) {
    const dt = t - r.beats[b];
    if (dt < 0 || dt > 2.5) continue;
    impulse += Math.sin(dt * 8.5) * Math.exp(-dt / 0.9);
  }
  return 0.055 * impulse * (0.35 + 0.65 * c.low) + 0.022 * (0.3 + 0.7 * c.mid) * Math.sin(t * 0.7);
}

export default {
  name: "dead-lsys-fern",
  about: "Barnsley's fern grown leaf by leaf by the chaos game; the kicks rock it on a spring and hurry the growing edge, a drop reseeds it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const pts = grown(d);
    const mirror = d.n % 2 === 1 ? -1 : 1;

    ctx.clearRect(0, 0, w, h);

    // the fern is 10 units tall on y in [0,10], x in about [-2.2, 2.7]
    const s = h * 0.08;
    const cx = w / 2, baseY = h * 0.97;
    const shown = Math.min(N, Math.floor(N * (1 - Math.pow(1 - Math.min(1, d.age / GROW), 3))));
    if (shown < 4) return;
    const edge = Math.max(0, shown - 1600);   // the growing edge: the newest leaves

    ctx.save();
    ctx.translate(cx, baseY);
    ctx.rotate(sway(r, c, t) * mirror);
    ctx.scale(mirror * s, -s);
    ctx.globalCompositeOperation = "lighter";

    // six bands from the heart to the edge; the edge glows with the highs
    const ink = 0.55 + 0.45 * c.full;
    const dot = 1.5 / s;                       // about a pixel and a half on screen
    for (let band = 0; band < BANDS; band++) {
      const i0 = Math.floor((band / BANDS) * shown);
      const i1 = band === BANDS - 1 ? shown : Math.floor(((band + 1) / BANDS) * shown);
      if (i1 <= i0) continue;
      const isEdge = i1 > edge;
      let alpha = isEdge ? 0.5 + 0.4 * c.high : 0.13 + 0.1 * (band / BANDS);
      alpha *= ink;
      ctx.fillStyle = `rgba(255,252,244,${Math.min(1, alpha)})`;
      ctx.beginPath();
      for (let i = i0; i < i1; i++) ctx.rect(pts[2 * i] - dot / 2, pts[2 * i + 1] - dot / 2, dot, dot);
      ctx.fill();
    }
    ctx.restore();
    ctx.globalCompositeOperation = "source-over";
  },
};
