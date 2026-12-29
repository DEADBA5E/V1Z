// dead-orbit-precession — Mercury's rosette: the ellipse that will not close.
//
// Newton alone would have Mercury retrace one fixed ellipse forever. It does
// not: each perihelion the orbit's axis has crept on by 43 arcseconds a century
// — the anomalous precession that only general relativity explained, Einstein's
// first triumph. We draw it true: a Kepler ellipse solved from Kepler's
// equation, but with the relativistic perihelion advance Δϖ = 6πGM/(a(1−e²)c²)
// per revolution, hugely magnified so the turning is visible. The planet whips
// round periapsis and the whole ellipse slowly wheels, the successive orbits
// never closing — a rosette. The lows wheel it faster, the highs sharpen the
// trace, the beat fires at each perihelion passage. A drop throws the orbit
// round to a fresh apsidal angle. Light on nothing.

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

function keplerE(M, e) {
  M = ((M % TAU) + TAU) % TAU;
  let E = e < 0.8 ? M : Math.PI;
  for (let i = 0; i < 14; i++) E -= (E - e * Math.sin(E) - M) / (1 - e * Math.cos(E));
  return E;
}

const E = 0.6;          // eccentricity, exaggerated past Mercury's 0.2056 for the eye
const PERIOD = 4.2;     // seconds a revolution at rest

export default {
  name: "dead-orbit-precession",
  about: "Mercury's rosette: a Kepler ellipse whose perihelion creeps by the relativistic advance each revolution, magnified until the turning is visible; the beat fires at perihelion",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const cx = w / 2, cy = h / 2;
    const beat = Math.pow(1 - c.phase, 2);

    // the relativistic advance per revolution, magnified to ~7 degrees, ridden by the lows
    const dphi = (0.045 + 0.11 * c.low);
    // mean anomaly advances uniformly; the apsidal angle turns with each revolution
    const revs = t / PERIOD * (0.8 + 0.4 * c.full);
    const M = TAU * revs;
    let ap = dphi * revs;                 // the wheeling apsidal angle
    // a drop throws the whole rosette to a fresh angle
    if (d) ap += (d.n * 1.7) + (d.age < 1 ? 1.7 * Math.min(1, d.age) : 0);

    const a = Math.min(w, h) * 0.42 * (0.92 + 0.2 * c.low);
    const b = a * Math.sqrt(1 - E * E);
    const foc = a * E;
    const cap = Math.cos(ap), sap = Math.sin(ap);
    // the sun sits at the shared focus, the rosette's ellipse centred on the
    // frame: perihelion to the right, the focus a distance a·e toward it
    const sux = cx + foc * cap, suy = cy + foc * sap;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineJoin = ctx.lineCap = "round";

    // the sun at the focus
    const sg = ctx.createRadialGradient(sux, suy, 0, sux, suy, 8 + 7 * beat);
    sg.addColorStop(0, `rgba(255,255,248,${0.55 + 0.45 * beat})`);
    sg.addColorStop(1, "rgba(255,240,220,0)");
    ctx.fillStyle = sg;
    ctx.beginPath(); ctx.arc(sux, suy, 8 + 7 * beat, 0, TAU); ctx.fill();

    // the wheeling ellipse, several recent apsidal angles overlaid as the rosette
    const PETALS = 9;
    for (let p = 0; p < PETALS; p++) {
      const app = ap - p * dphi;          // older revolutions at earlier angles
      const cp = Math.cos(app), sp = Math.sin(app);
      const ocx = cx, ocy = cy;
      const fade = (1 - p / PETALS);
      ctx.strokeStyle = `rgba(255,247,236,${(0.05 + 0.16 * fade) * (0.5 + 0.5 * c.mid)})`;
      ctx.lineWidth = 0.8 + 0.8 * fade * c.high;
      ctx.beginPath();
      ctx.ellipse(ocx, ocy, a, b, app, 0, TAU);
      ctx.stroke();
    }

    // the planet: mean anomaly uniform, eccentric anomaly from Kepler
    const Ec = keplerE(M, E);
    const x0 = a * (Math.cos(Ec) - E), y0 = b * Math.sin(Ec);
    const px = sux + x0 * cap - y0 * sap;
    const py = suy + x0 * sap + y0 * cap;

    // a short bright trace of the current revolution
    ctx.beginPath();
    const TR = 80;
    for (let k = TR; k >= 0; k--) {
      const Mk = M - (k / TR) * TAU * 0.5;
      const Ek = keplerE(Mk, E);
      const tx = a * (Math.cos(Ek) - E), ty = b * Math.sin(Ek);
      const qx = sux + tx * cap - ty * sap, qy = suy + tx * sap + ty * cap;
      k === TR ? ctx.moveTo(qx, qy) : ctx.lineTo(qx, qy);
    }
    ctx.strokeStyle = `rgba(255,250,242,${0.32 + 0.32 * c.high})`;
    ctx.lineWidth = 1.4 + 1.6 * c.high;
    ctx.stroke();

    // the planet, flaring as it whips perihelion (when sin E ≈ 0, E near 0)
    const peri = Math.exp(-Math.pow(Math.sin(Ec / 2), 2) / 0.02); // 1 near E=0
    const pr = (3 + 2.5 * c.full + 3 * peri + 2.5 * beat);
    const g = ctx.createRadialGradient(px, py, 0, px, py, pr * 3);
    g.addColorStop(0, `rgba(255,255,250,${0.55 + 0.4 * peri + 0.3 * beat})`);
    g.addColorStop(1, "rgba(255,240,220,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(px, py, pr * 3, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
