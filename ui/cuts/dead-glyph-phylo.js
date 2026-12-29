// dead-glyph-phylo — phyllotaxis: a sunflower head of seeds at the golden angle.
//
// Nature's own compass-and-rule: place seed n at angle n·137.508° (the golden
// angle, φ's own turn) and radius √n, and the seeds pack into the sunflower's
// head, its spirals counting out consecutive Fibonacci numbers. Here the head
// grows forever: new seeds rise from the heart on the beat and drift outward,
// and the whole head turns slowly with the mids. The lows swell the seeds;
// the highs sharpen their rims; a drop scatters the head outward in a burst
// and it grows back from the heart. Light on nothing: only the seeds are drawn.

const TAU = Math.PI * 2;
const GOLDEN = Math.PI * (3 - Math.sqrt(5));   // 137.5077640... degrees, in radians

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

const N = 900;          // seeds in the head
const BRIGHT = 6;       // brightness bands (one path per band)

export default {
  name: "dead-glyph-phylo",
  about: "a sunflower head of seeds at the golden angle, growing forever; new seeds rise on the beat, the lows swell them, a drop scatters the head and it grows back",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const ink = Math.min(1, 0.42 + 0.5 * c.full);
    const strike = Math.pow(1 - c.phase, 3);
    // the head turns slowly with the mids; the seeds' size swells with the lows
    const rot = 0.05 * t + 0.4 * c.mid * Math.sin(t * 0.17);
    const spacing = Math.min(w, h) * 0.017;
    const R = Math.min(w, h) * 0.46;

    // a drop: the whole head is flung outward for a moment and grows back
    let burst = 0;
    if (d && d.age < 3 * beat) burst = Math.sin(Math.PI * Math.min(1, d.age / (3 * beat)));

    // seeds rise from the heart with time
    const seedR = (2.2 + 3.4 * c.low) * (0.8 + 0.5 * strike);

    // batch seeds into brightness bands, one path each
    const paths = [];
    for (let b = 0; b < BRIGHT; b++) paths.push([]);
    for (let k = 0; k < N; k++) {
      const idx = k;
      const ang = idx * GOLDEN + rot;
      let rr = spacing * Math.sqrt(idx);
      if (burst > 0) rr *= 1 + burst * 0.35 * (rr / R);
      if (rr > R) continue;
      const x = cx + rr * Math.cos(ang), y = cy + rr * Math.sin(ang);
      // brightness: youngest seeds brightest near the heart; a faint fade with radius
      let a = 0.55 * ink * (1 - (rr / R) * 0.5);
      // the beat: seeds near the heart (newest) catch it
      a += 0.35 * strike * Math.max(0, 1 - rr / (spacing * 14));
      if (a < 0.02) continue;
      const b = Math.min(BRIGHT - 1, Math.floor(a * BRIGHT));
      paths[b].push([x, y]);
    }
    for (let b = 0; b < BRIGHT; b++) {
      if (!paths[b].length) continue;
      ctx.beginPath();
      const a = Math.min(1, ((b + 1) / BRIGHT) * 0.9);
      for (const [x, y] of paths[b]) {
        ctx.moveTo(x + seedR, y);
        ctx.arc(x, y, seedR, 0, TAU);
      }
      ctx.fillStyle = `rgba(255,249,240,${a})`;
      ctx.fill();
    }

    // the heart: a small bright core on the beat
    const hr = Math.max(1.2, spacing * 0.35) * (1 + 0.6 * strike);
    const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, hr * 5);
    g.addColorStop(0, `rgba(255,253,248,${0.45 + 0.5 * strike})`);
    g.addColorStop(1, "rgba(255,244,228,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(cx, cy, hr * 5, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
