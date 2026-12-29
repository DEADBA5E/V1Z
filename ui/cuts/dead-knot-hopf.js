// dead-knot-hopf — the Hopf fibration: a ball filled with circles, every two
// of them linked once.
//
// The Hopf fibration threads the 3-sphere with circles — the fibres of the
// map S³ → S² — such that any two fibres are linked. Here a fibre is the
// circle   (a·e^{iθ}, b·e^{iθ})  with  |a|² + |b|² = 1,  a = cos u,
// b = sin u·e^{iψ},  stereographically projected from the 3-sphere to space:
//   (X,Y,Z) = (x₁, x₂, x₃)/(1 − x₄).
// A few fibres for several (u, ψ) are drawn as linked circles filling a ball,
// back to front by their projected depth so each pair reads its one link, and
// the ball is tumbled slowly. The mids turn the ball, the bass swells it, the
// beat brightens the nearer circles; a drop spins the whole fibration and
// lets the circles glow. Light on nothing.

const TAU = Math.PI * 2;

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
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// fibres: a few latitudes u, and ψ round each, so the circles fill a ball
const US = [0.1, 0.3, 0.5, 0.7, 0.86];
const PSI_N = 7;
const STEPS = 36;
let cache = null;   // [u][psi] -> array of [X,Y,Z] in the fibration's rest frame

function fibres() {
  if (cache) return cache;
  cache = [];
  for (let ui = 0; ui < US.length; ui++) {
    const u = US[ui];
    const cu = Math.cos(u), su = Math.sin(u);
    const ring = [];
    for (let k = 0; k < PSI_N; k++) {
      const psi = TAU * k / PSI_N;
      const pts = [];
      for (let s = 0; s <= STEPS; s++) {
        const th = TAU * s / STEPS;
        const x1 = cu * Math.cos(th), x2 = cu * Math.sin(th);
        const x3 = su * Math.cos(th + psi), x4 = su * Math.sin(th + psi);
        const den = 1 - x4;
        pts.push([x1 / den, x2 / den, x3 / den]);
      }
      ring.push(pts);
    }
    cache.push(ring);
  }
  return cache;
}

export default {
  name: "dead-knot-hopf",
  about: "the Hopf fibration: a ball filled with circles, every two linked once, stereographically projected and tumbled; the mids turn it, a drop spins and glows it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.34 * (0.9 + 0.3 * c.low);

    let spin = 0;
    if (d && d.age < 2 * beat) {
      const k = d.age / (2 * beat);
      spin = Math.pow(1 - k, 2);
    }

    const turn = t * (0.10 + 0.18 * c.mid) + spin * 4.0;
    const tilt = 0.5 + 0.14 * Math.sin(t * 0.05);
    const cosX = Math.cos(tilt), sinX = Math.sin(tilt);
    const cosY = Math.cos(turn), sinY = Math.sin(turn);

    // project every fibre to 2D, in segments, and sort by depth
    const segs = [];
    let zmin = 1e9, zmax = -1e9;
    const fib = fibres();
    for (const ring of fib) {
      for (const pts of ring) {
        const pr = [];
        for (const [X, Y, Z] of pts) {
          const y1 = Y * cosX - Z * sinX, z1 = Y * sinX + Z * cosX;
          const x2 = X * cosY + z1 * sinY, z2 = -X * sinY + z1 * cosY;
          pr.push([cx + x2 * S, cy + y1 * S, z2]);
        }
        for (let s = 0; s < STEPS; s++) {
          const a = pr[s], b = pr[s + 1];
          segs.push([a[0], a[1], b[0], b[1], (a[2] + b[2]) / 2]);
        }
      }
    }
    for (const s of segs) { if (s[4] < zmin) zmin = s[4]; if (s[4] > zmax) zmax = s[4]; }
    const zr = Math.max(1e-6, zmax - zmin);
    segs.sort((a, b) => a[4] - b[4]);

    const strike = Math.pow(1 - c.phase, 2);
    const glow = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;

    ctx.globalCompositeOperation = "lighter";
    const B = 10;
    for (let g = 0; g < B; g++) {
      const a0 = Math.floor((g / B) * segs.length), a1 = Math.floor(((g + 1) / B) * segs.length);
      if (a1 <= a0) continue;
      const depth = (segs[Math.floor((a0 + a1) / 2)][4] - zmin) / zr;
      const alpha = Math.min(1, (0.16 + 0.68 * depth) * (0.55 + 0.45 * c.full) + 0.3 * glow);
      const lw = Math.max(0.6, (0.6 + 1.9 * depth) * (1 + 0.5 * strike) * (S / 170));
      ctx.strokeStyle = `rgba(255,252,246,${alpha})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      for (let k = a0; k < a1; k++) {
        ctx.moveTo(segs[k][0], segs[k][1]);
        ctx.lineTo(segs[k][2], segs[k][3]);
      }
      ctx.stroke();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
