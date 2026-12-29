// dead-nodal-ellipse — the nodal lines of a drum skinned over an ellipse.
//
// A membrane stretched over an ellipse vibrates in modes whose nodal lines are
// confocal conics: ellipses and hyperbolas all sharing the same two foci. In
// elliptic coordinates (x = c·cosh μ·cos ν, y = c·sinh μ·sin ν) the nodal
// ellipses are μ = const and the nodal hyperbolas ν = const — the zero sets of
// the radial and angular Mathieu functions. Drawn here is one such mode: the
// boundary ellipse, p confocal ellipses within it (the bass) and q confocal
// hyperbolas crossing them (the mids). The highs set how bright the plate
// sings; a drop jumps the mode. Light on nothing.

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

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-nodal-ellipse",
  about: "an elliptical drum's nodal lines: confocal ellipses and hyperbolas sharing two foci (the zeros of the Mathieu functions); the bass picks the ellipses, the mids the hyperbolas",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h / 2;
    const A = Math.min(w, h) * 0.44;       // semi-major
    const ratio = 0.60;                    // semi-minor / semi-major
    const B = A * ratio;
    const c0 = Math.sqrt(A * A - B * B);   // half the focal distance
    const mu0 = Math.acosh(A / c0);        // the boundary ellipse, μ = μ0

    // the mode: p confocal ellipses (bass), q confocal hyperbolas (mids)
    let p = Math.max(1, Math.min(4, 1 + Math.round(c.low * 3)));
    let q = Math.max(2, Math.min(6, 2 + Math.round(c.mid * 4)));
    let flash = 0;
    if (d && d.age < beat * 2) {
      p = 4; q = 6;
      flash = Math.pow(1 - d.age / (beat * 2), 2);
    }

    const alpha = Math.min(1, 0.5 + 0.5 * c.full + 0.4 * flash);

    // the figure, batched into one path: p ellipses, q hyperbolas (2 branches)
    const build = () => {
      ctx.beginPath();
      for (let k = 1; k <= p; k++) {
        const mu = mu0 * k / (p + 1);
        const rx = c0 * Math.cosh(mu), ry = c0 * Math.sinh(mu);
        for (let i = 0; i <= 80; i++) {
          const nu = (i / 80) * TAU;
          const x = cx + rx * Math.cos(nu), y = cy + ry * Math.sin(nu);
          if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
        }
      }
      for (let k = 0; k < q; k++) {
        const nu = (Math.PI / q) * (k + 0.5);
        for (const sgn of [1, -1]) {
          let first = true;
          for (let i = 0; i <= 64; i++) {
            const mu = -mu0 + (2 * mu0) * i / 64;
            const x = cx + sgn * c0 * Math.cosh(mu) * Math.cos(nu);
            const y = cy + sgn * c0 * Math.sinh(mu) * Math.sin(nu);
            if (first) { ctx.moveTo(x, y); first = false; } else ctx.lineTo(x, y);
          }
        }
      }
    };

    const stroke = (lw, a) => {
      build();
      ctx.strokeStyle = `rgba(255,250,242,${a})`;
      ctx.lineWidth = lw;
      ctx.lineCap = "round";
      ctx.stroke();
    };
    stroke(3.0, 0.13 * alpha);
    stroke(1.0, 0.8 * alpha);

    // the boundary ellipse, bright on the beat
    ctx.strokeStyle = `rgba(255,246,232,${0.22 + 0.16 * c.full + 0.35 * flash})`;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.ellipse(cx, cy, A, B, 0, 0, TAU);
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
