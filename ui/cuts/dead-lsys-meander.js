// dead-lsys-meander — a river winding itself into bends, and cutting them off.
//
// A river in a flat valley does not run straight: the least disturbance
// starts a bend, and the bend feeds on itself — flow is faster on the outer
// bank and slower on the inner, so the outer bank erodes and the inner bank
// fills, and the bend grows and walks downstream. The channel's direction
// along its length follows a sine-generated curve (the shape a real meander
// takes); its sinuosity — path length over valley length — rises as the bends
// deepen. When a bend's neck pinches shut, the river cuts across it, leaving
// the loop behind as an oxbow lake. Here the bass is the discharge (it widens
// the channel and drives the bends downstream), the mids set how much the
// river wanders, the highs ride the channel as a bright current, and a drop
// is the flood that cuts the tightest bend — the channel straightens and the
// old loop lingers behind as a fading oxbow. Light on nothing: only the
// channel and its cutoffs are drawn.

const BENDS = 4.0;        // how many bends the channel carries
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

// the last drop at or before t; the track's start is the first flood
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

// per flood: its own winding number and handedness, so each river is its own
let cache = { drop: -1, phase0: 0, wav: BENDS };

function river(drop) {
  if (cache.drop === drop.n) return cache;
  const rnd = prng(0x6d4e ^ (drop.n * 7919));
  cache = { drop: drop.n, phase0: rnd() * TAU, wav: BENDS + (rnd() - 0.5) * 0.8 };
  return cache;
}

export default {
  name: "dead-lsys-meander",
  about: "a river meandering by the sine-generated curve, its bends deepening and walking downstream; the bass is the discharge, a drop is the flood that cuts the tightest bend and leaves an oxbow behind",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const rv = river(d);

    ctx.clearRect(0, 0, w, h);

    const ink = 0.55 + 0.45 * c.full;
    // the river re-meanders after each flood: sinuosity climbs from a low
    // value back to a full wander over the phrase, and the bends walk
    // downstream with the bass
    const grow = Math.min(1, d.age / 9);
    const amp = (0.1 + 0.32 * grow) * (0.75 + 0.5 * c.mid);
    const drift = t * (0.05 + 0.1 * c.low);

    // the channel: a sine-generated curve down the frame, tapered at its ends
    const N = 150;
    const xs = new Float32Array(N), ys = new Float32Array(N);
    for (let k = 0; k < N; k++) {
      const s = k / (N - 1);
      const y = h * (0.06 + 0.88 * s);
      const taper = Math.sin(Math.PI * s);
      const x = w / 2 + amp * w * 0.9 * taper * Math.sin(TAU * rv.wav * s + rv.phase0 + drift);
      xs[k] = x;
      ys[k] = y;
    }

    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // the channel, in a wide dim bed and a bright thread
    const bed = Math.max(2, h * 0.048 * (0.6 + 0.5 * c.low));
    const thread = Math.max(1, h * 0.010 * (0.7 + 0.4 * c.low));
    ctx.strokeStyle = `rgba(255,248,236,${0.14 * ink})`;
    ctx.lineWidth = bed;
    ctx.beginPath();
    ctx.moveTo(xs[0], ys[0]);
    for (let k = 1; k < N; k++) ctx.lineTo(xs[k], ys[k]);
    ctx.stroke();
    ctx.strokeStyle = `rgba(255,253,248,${0.75 * ink})`;
    ctx.lineWidth = thread;
    ctx.beginPath();
    ctx.moveTo(xs[0], ys[0]);
    for (let k = 1; k < N; k++) ctx.lineTo(xs[k], ys[k]);
    ctx.stroke();

    // the highs ride the channel as a bright current
    if (c.high > 0.12) {
      const pulse = (t * 0.6) % 1;
      const p0 = Math.floor(pulse * (N - 8));
      ctx.strokeStyle = `rgba(255,255,252,${0.55 * c.high * ink})`;
      ctx.lineWidth = Math.max(1, thread * 1.6);
      ctx.beginPath();
      ctx.moveTo(xs[p0], ys[p0]);
      for (let k = p0; k < p0 + 8 && k < N; k++) ctx.lineTo(xs[k], ys[k]);
      ctx.stroke();
    }

    // a flood cuts the tightest bend: the old, deeply-wound channel lingers
    // as a fading ghost while the new, straighter one re-meanders
    if (d.n > 0 && d.age < 2.5) {
      const fade = Math.max(0, 1 - d.age / 2.5);
      const oldAmp = 0.42 * (0.75 + 0.5 * c.mid);
      ctx.strokeStyle = `rgba(255,248,236,${0.13 * fade * ink})`;
      ctx.lineWidth = Math.max(0.8, h * 0.008 * fade);
      ctx.beginPath();
      for (let k = 0; k < N; k++) {
        const s = k / (N - 1);
        const y = h * (0.06 + 0.88 * s);
        const x = w / 2 + oldAmp * w * 0.9 * Math.sin(Math.PI * s) * Math.sin(TAU * rv.wav * s + rv.phase0 + drift - 0.5);
        if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }

    // the flood: a bright surge runs down the channel in the drop's first beat
    if (d.n > 0 && d.age < 1.1) {
      const k2 = Math.min(1, d.age / 1.1);
      const surge = (1 - k2) * 0.9;
      const p0 = Math.floor(k2 * (N - 6));
      ctx.strokeStyle = `rgba(255,255,252,${surge})`;
      ctx.lineWidth = Math.max(1.5, thread * 2.2 * (1 - k2) + 1);
      ctx.beginPath();
      ctx.moveTo(xs[p0], ys[p0]);
      for (let k = p0; k < p0 + 6 && k < N; k++) ctx.lineTo(xs[k], ys[k]);
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
