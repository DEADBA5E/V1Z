// dead-lsys-phyllotaxis — a sunflower head grown by the golden angle.
//
// The florets of a sunflower head are not scattered: each new one lands at
// the golden angle (about 137.5°) past the one before, on a Fermat spiral
// whose radius grows as the square root of the count, so the seeds pack the
// disk at a constant density and line themselves into two crossing families
// of spirals whose counts are consecutive Fibonacci numbers (34 and 55, 55
// and 89). It is the same rule that packs a pine cone and a pine cone's
// spiral, and it is optimal packing: the angle that best avoids the previous
// seeds is the golden angle, the most irrational of angles. Here the head
// assembles itself floret by floret from the centre, the newest (the growing
// spiral edge) catching the highs; the lows fatten the seeds, each kick
// hurries the growth, and a drop sows a fresh head. Light on nothing: only
// the florets are drawn.

const N = 2600;            // florets in a full head
const GROW = 17;           // seconds from the first floret to a full head
const GA = Math.PI * (3 - Math.sqrt(5));   // the golden angle, 2π(2-φ) ≈ 137.5°
const TAU = Math.PI * 2;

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

// the last drop at or before t; the track's start is the first sowing
function lastDrop(r, t) {
  let out = { t: 0, n: 0 };
  let n = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = { t: m.t, n }; } }
  return { ...out, age: t - out.t };
}

function prng(seed) {
  let s = (seed >>> 0) || 1;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}

// one sowing's florets, in the order the head lays them (n = 0 is the heart)
let cache = { drop: -1, pts: null };

function grown(drop) {
  if (cache.drop === drop.n) return cache.pts;
  const rnd = prng(0x51f3 ^ (drop.n * 104729));
  // each head leans a little, and its first floret starts at a random turn
  const lean = 0.06 * (rnd() - 0.5);
  const start = rnd() * TAU;
  const pts = new Float32Array(N * 2);
  for (let n = 0; n < N; n++) {
    const r = Math.sqrt(n / N);
    const th = start + n * GA;
    // a whisper of per-floret jitter so the head is organic, not plotted
    const j = 1 + lean * r + (rnd() - 0.5) * 0.012;
    pts[2 * n] = Math.cos(th) * r * j;
    pts[2 * n + 1] = Math.sin(th) * r * j;
  }
  cache = { drop: drop.n, pts };
  return pts;
}

export default {
  name: "dead-lsys-phyllotaxis",
  about: "a sunflower head laid by the golden angle: florets at 137.5° on a Fermat spiral, packing into Fibonacci spiral arms; the lows fatten them, the highs light the growing edge, a drop sows a fresh head",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const pts = grown(d);

    ctx.clearRect(0, 0, w, h);

    // growth: a beat gives the head a little burst, so it lays florets in
    // pulses; the head is full over the phrase
    const kick = Math.max(0, 1 - c.phase);
    const frac = Math.min(1, d.age / GROW);
    const shown = Math.max(1, Math.floor(N * frac));
    const edge = Math.max(0, shown - Math.min(140, shown * 0.1));   // the newest florets

    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * 0.46;
    const ink = 0.7 + 0.3 * c.full;
    const dot = Math.max(0.8, R * 0.011 * (0.7 + 0.55 * c.low));

    ctx.globalCompositeOperation = "lighter";

    // the full head, even, so the spiral packing reads from the geometry
    // alone and the scene still shows through it
    ctx.fillStyle = `rgba(255,252,244,${(0.20 + 0.10 * c.full) * ink})`;
    ctx.beginPath();
    for (let n = 0; n < shown; n++) {
      const x = cx + pts[2 * n] * R, y = cy + pts[2 * n + 1] * R;
      ctx.moveTo(x + dot, y);
      ctx.arc(x, y, dot, 0, TAU);
    }
    ctx.fill();

    // the Fibonacci arms: one family of parastichy spirals (34 of them) turns
    // in the light, a band of it glowing and walking around the head on the
    // mids, so the packing shows itself as a turning pinwheel
    const ARMS = 34, BAND = 6;
    const armOff = Math.floor((t * 0.5 + d.n * 4) * ARMS / 8) % ARMS;
    if (shown > 60) {
      ctx.fillStyle = `rgba(255,255,250,${(0.36 + 0.22 * c.mid) * ink})`;
      ctx.beginPath();
      const rr = dot * 0.85;
      for (let n = 0; n < shown; n++) {
        let a = n % ARMS - armOff;
        if (a < 0) a += ARMS;
        if (a >= BAND) continue;
        const x = cx + pts[2 * n] * R, y = cy + pts[2 * n + 1] * R;
        ctx.moveTo(x + rr, y);
        ctx.arc(x, y, rr, 0, TAU);
      }
      ctx.fill();
    }

    // the growing edge: the newest florets, the spiral being laid, lit by the highs
    if (edge < shown) {
      ctx.fillStyle = `rgba(255,255,250,${(0.3 + 0.45 * c.high * (0.5 + 0.5 * kick)) * ink})`;
      ctx.beginPath();
      const rr = dot * 1.15;
      for (let n = edge; n < shown; n++) {
        const x = cx + pts[2 * n] * R, y = cy + pts[2 * n + 1] * R;
        ctx.moveTo(x + rr, y);
        ctx.arc(x, y, rr, 0, TAU);
      }
      ctx.fill();
    }

    // a drop: a bright ring sweeps out from the heart as the new head begins
    if (d.n > 0 && d.age < 0.9) {
      const k = 1 - d.age / 0.9;
      ctx.strokeStyle = `rgba(255,255,250,${0.5 * k})`;
      ctx.lineWidth = Math.max(1, h * 0.006 * k);
      ctx.beginPath();
      ctx.arc(cx, cy, R * (0.05 + 0.7 * (1 - k)), 0, TAU);
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
