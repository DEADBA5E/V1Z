// dead-orbit-orrery — an orrery of true Kepler ellipses laid over the scene.
//
// Seven bodies circle a sun that sits at the shared focus of every ellipse, as
// Kepler's first law puts it. Each body's angle is not cranked at a constant
// rate: the mean anomaly advances uniformly and the eccentric anomaly is solved
// from Kepler's equation M = E − e·sin E every frame, so the bodies hurry at
// periapsis and loiter at apoapsis, the second law made visible. Each carries a
// short fading trail. Orbits precess slowly; the lows widen the sweep, the highs
// sharpen the points, every beat the sun breathes. A drop re-deals the system
// from a new seed. Light on nothing: the empty sky stays transparent.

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
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null, n = -1;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

// solve Kepler's equation M = E − e·sin E by Newton's method
function keplerE(M, e) {
  M = ((M % TAU) + TAU) % TAU;
  let E = e < 0.8 ? M : Math.PI;
  for (let i = 0; i < 12; i++) E -= (E - e * Math.sin(E) - M) / (1 - e * Math.cos(E));
  return E;
}

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

// build a solar system from a seed: seven orbits with growing axes and tilts
function system(seed) {
  const bodies = [];
  const N = 7;
  for (let i = 0; i < N; i++) {
    const h1 = hash(seed * 91 + i * 13), h2 = hash(seed * 57 + i * 29), h3 = hash(seed * 31 + i * 47);
    const a = 0.16 + 0.74 * Math.pow(i / (N - 1), 1.25);        // semi-major axis, 0..1 of the sky
    const ecc = 0.05 + 0.5 * h1 * (0.35 + 0.65 * (i / (N - 1))); // the outer ones are the excentrics
    bodies.push({
      a, e: ecc,
      period: Math.pow(a, 1.5) * (5.5 + 2.5 * h2),               // Kepler's third law: T ∝ a^1.5
      M0: h3 * TAU,
      prec: (h2 - 0.5) * 0.05,                                   // slow apsidal precession
      phase0: h1 * TAU,
      size: 1.2 + 2.4 * (1 - i / N) * (0.5 + 0.5 * h3),
    });
  }
  return bodies;
}

let seededFor = -1, bodies = system(0);

export default {
  name: "dead-orbit-orrery",
  about: "an orrery of true Kepler ellipses: the sun at the focus, bodies hurrying at periapsis by Kepler's equation; a drop re-deals the system",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    if (d && d.n !== seededFor) { seededFor = d.n; bodies = system(d.n + 1); }

    const cx = w / 2, cy = h * 0.5;
    const sky = Math.min(w, h) * 0.46 * (0.9 + 0.25 * c.low);
    const beat = Math.pow(1 - c.phase, 3);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineJoin = ctx.lineCap = "round";

    // the sun, breathing on the beat
    const sunR = 3 + 4 * c.full + 7 * beat;
    const sg = ctx.createRadialGradient(cx, cy, 0, cx, cy, sunR * 4);
    sg.addColorStop(0, `rgba(255,255,248,${0.5 + 0.5 * beat})`);
    sg.addColorStop(1, "rgba(255,240,220,0)");
    ctx.fillStyle = sg;
    ctx.beginPath(); ctx.arc(cx, cy, sunR * 4, 0, TAU); ctx.fill();

    for (let i = 0; i < bodies.length; i++) {
      const b = bodies[i];
      const a = b.a * sky;
      const ap = b.prec * t + b.phase0;                 // apsidal angle
      const cap = Math.cos(ap), sap = Math.sin(ap);
      const be = a * Math.sqrt(1 - b.e * b.e);          // semi-minor
      const foc = a * b.e;

      // the orbit ellipse, faint, centred so the sun is at its focus
      const ocx = cx - foc * cap, ocy = cy - foc * sap;
      ctx.strokeStyle = `rgba(255,246,232,${0.10 + 0.08 * c.mid})`;
      ctx.lineWidth = 0.8;
      ctx.beginPath();
      ctx.ellipse(ocx, ocy, a, be, ap, 0, TAU);
      ctx.stroke();

      // the body: mean anomaly uniform, eccentric from Kepler, true from E
      const M = b.M0 + TAU * t / b.period;
      const E = keplerE(M, b.e);
      // position in the orbital frame (focus at origin)
      const x0 = a * (Math.cos(E) - b.e), y0 = be * Math.sin(E);
      const px = cx + x0 * cap - y0 * sap;
      const py = cy + x0 * sap + y0 * cap;

      // a fading trail of recent true-anomaly positions
      const TRAIL = 26;
      ctx.beginPath();
      for (let k = TRAIL; k >= 0; k--) {
        const Mk = M - TAU * (k / TRAIL) * (0.12 / b.period) * (1 + b.e * 3);
        const Ek = keplerE(Mk, b.e);
        const tx = a * (Math.cos(Ek) - b.e), ty = be * Math.sin(Ek);
        const qx = cx + tx * cap - ty * sap, qy = cy + tx * sap + ty * cap;
        k === TRAIL ? ctx.moveTo(qx, qy) : ctx.lineTo(qx, qy);
      }
      ctx.strokeStyle = `rgba(255,250,240,${0.28 + 0.3 * c.high})`;
      ctx.lineWidth = 1.1 + 1.4 * c.high;
      ctx.stroke();

      // the point of light, brighter at the whip-round periapsis
      const speedGlow = 1 - (b.e === 0 ? 0 : Math.abs(Math.sin(E)) * b.e);
      const pr = b.size * (1 + 0.8 * beat) * (1 + 0.5 * c.high);
      ctx.fillStyle = `rgba(255,252,246,${0.5 + 0.45 * beat + 0.2 * speedGlow})`;
      ctx.beginPath(); ctx.arc(px, py, pr, 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
