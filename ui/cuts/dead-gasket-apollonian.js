// dead-gasket-apollonian — the Apollonian gasket, circles packed so that every
// gap holds a circle tangent to three others, grown by Descartes' theorem.
// The circles bloom in from the largest to the smallest, each new one swelling
// to its full size and settling; the full band is the bloom's speed, the lows
// fatten the line, and a drop blooms the whole gasket bright. Light on
// nothing: only the circles.

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats), bar = find(bars);
  const e = r.energy, hz = e.hz;
  const at = (tt) => {
    const u = Math.max(0, Math.min(e.full.length - 1, tt * hz));
    const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
    return (arr) => arr[i] + (arr[j] - arr[i]) * f;
  };
  return { beat: b, bar, low: at(t)(e.low), full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const beatLen = (r) => 60 / r.bpm;
const barLen = (r) => 4 * beatLen(r);

const MIN_R = 0.010;    // smallest circle, in units of the outer radius
let circles = null;     // sorted by radius descending, normalized (outer radius 1)
let total = 0;

// The centre of the circle tangent to three given mutually-tangent circles,
// from its known curvature: solving the tangency equations as a linear system
// (external for inner circles, internal for the enclosing outer circle).
function centre(a, b, c, k4) {
  const rd = 1 / k4;
  const T = (p) => (p.k > 0 ? rd + 1 / p.k : 1 / -p.k - rd);
  const Ta = T(a), Tb = T(b), Tc = T(c);
  const A1 = 2 * (a.x - b.x), B1 = 2 * (a.y - b.y);
  const C1 = (a.x * a.x + a.y * a.y - b.x * b.x - b.y * b.y) + (Tb * Tb - Ta * Ta);
  const A2 = 2 * (a.x - c.x), B2 = 2 * (a.y - c.y);
  const C2 = (a.x * a.x + a.y * a.y - c.x * c.x - c.y * c.y) + (Tc * Tc - Ta * Ta);
  const det = A1 * B2 - A2 * B1;
  if (Math.abs(det) < 1e-12) return null;
  return { x: (C1 * B2 - C2 * B1) / det, y: (A1 * C2 - A2 * C1) / det };
}

function build() {
  if (circles) return;
  const R = 2 / Math.sqrt(3);                    // circumradius of the 3-circle triangle
  const outer = 1 + R;                           // the enclosing circle's radius
  const seed = [
    { k: -1 / outer, x: 0, y: 0 },               // the enclosing circle, signed negative
    { k: 1, x: 0, y: -R },
    { k: 1, x: 1, y: 1 / Math.sqrt(3) },
    { k: 1, x: -1, y: 1 / Math.sqrt(3) },
  ];
  const key = (c) => `${c.k.toFixed(5)},${c.x.toFixed(5)},${c.y.toFixed(5)}`;
  const seen = new Set(seed.map(key));
  const out = [...seed];
  const triples = [];
  for (let i = 0; i < 4; i++) for (let j = i + 1; j < 4; j++) for (let l = j + 1; l < 4; l++) triples.push([seed[i], seed[j], seed[l]]);
  const seenTriples = new Set();
  let guard = 0;
  while (triples.length && guard++ < 200000) {
    const [a, b, c] = triples.pop();
    const tk = [key(a), key(b), key(c)].sort().join("|");
    if (seenTriples.has(tk)) continue;
    seenTriples.add(tk);
    const s1 = a.k + b.k + c.k;
    const s2 = a.k * b.k + b.k * c.k + c.k * a.k;
    if (s2 < 0) continue;
    const sqrtd = Math.sqrt(s2);
    for (const sign of [1, -1]) {
      const k4 = s1 + sign * 2 * sqrtd;
      if (Math.abs(k4) < 1e-9 || k4 <= 0) continue;         // keep only the inner circles
      if (!(1 / k4 > MIN_R * outer)) continue;
      const ctr = centre(a, b, c, k4);
      if (!ctr) continue;
      const d = { k: k4, x: ctr.x, y: ctr.y };
      const dk = key(d);
      if (seen.has(dk)) continue;
      seen.add(dk);
      out.push(d);
      triples.push([a, b, d], [a, c, d], [b, c, d]);
    }
  }
  // normalize: outer radius becomes 1
  circles = out.map((c) => ({ x: c.x / outer, y: c.y / outer, r: (1 / c.k) / outer }))
    .sort((p, q) => q.r - p.r);
  total = circles.length;
}

export default {
  name: "dead-gasket-apollonian",
  about: "the Apollonian gasket: circles blooming into every gap by Descartes' theorem, largest first; the full band is their speed, a drop blooms the whole gasket",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    build();
    const d = lastDrop(r, t);

    // bloom from largest to smallest over an 8-bar loop
    const cyc = (t / (8 * barLen(r))) % 1;
    const n = Math.floor(Math.pow(cyc, 0.8) * total);
    const fresh = 10;

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.47;
    const breathe = 1 + 0.03 * c.low;              // the whole gasket swells with the lows

    ctx.clearRect(0, 0, w, h);
    ctx.translate(cx, cy);
    ctx.scale(S * breathe, S * breathe);

    const ring = (cc, rad, lw, alpha) => {
      ctx.beginPath();
      ctx.arc(cc.x, cc.y, rad, 0, Math.PI * 2);
      ctx.strokeStyle = `rgba(255,255,252,${alpha})`;
      ctx.lineWidth = lw / S;
      ctx.stroke();
    };

    // the settled circles, faint
    ctx.globalAlpha = 1;
    for (let i = 0; i < Math.max(0, n - fresh); i++) ring(circles[i], circles[i].r, 1.0, 0.30);

    // the freshest circles, blooming from a point to their full size
    for (let i = Math.max(0, n - fresh); i < n; i++) {
      const cc = circles[i];
      const bloom = 1 - (n - i) / (fresh + 1);
      ring(cc, cc.r * (0.2 + 0.8 * bloom), 1.3, 0.5 + 0.45 * c.full);
    }

    // a drop blooms the whole gasket bright
    if (d && d.age < 0.9 * beatLen(r)) {
      const flash = Math.max(0, 1 - d.age / (0.9 * beatLen(r)));
      for (let i = 0; i < n; i++) ring(circles[i], circles[i].r, 1.6, 0.85 * flash);
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
  },
};
