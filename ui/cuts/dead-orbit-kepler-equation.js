// dead-orbit-kepler-equation — Kepler's equation, drawn as it is solved.
//
// The heart of predicting an orbit: you know the time, so you know the mean
// anomaly M, which grows uniformly; you want the body's true place. There is no
// closed form — Kepler's equation M = E − e·sin E must be solved for the
// eccentric anomaly E, and from E the true anomaly follows. The classical
// picture makes it geometry: draw the orbit's auxiliary circle, and the body is
// the circle's point squashed toward the major axis by the ellipse's b/a. Here
// that diagram is alive: the radius vector sweeps, the auxiliary circle and the
// inscribed ellipse are drawn, the construction lines — the perpendicular from
// the circle down to the orbit — are shown, and the focus flares at the sun.
// The lows set the eccentricity, the highs sharpen the construction, the beat
// marks each passage of periapsis, a drop re-sets the clock. Light on nothing.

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

export default {
  name: "dead-orbit-kepler-equation",
  about: "Kepler's equation drawn as it is solved: the auxiliary circle, the inscribed ellipse, the perpendicular construction from circle to orbit; eccentricity rides the lows, the beat marks periapsis",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const cx = w / 2, cy = h / 2;
    const beat = Math.pow(1 - c.phase, 2);

    // eccentricity rides the low band (a drop throws it high, then settles)
    let e = 0.25 + 0.6 * c.low;
    if (d && d.age < 2 * (60 / r.bpm)) e = Math.min(0.9, e + 0.4 * (1 - d.age / (2 * (60 / r.bpm))));
    e = Math.min(0.88, Math.max(0.05, e));

    const a = Math.min(w, h) * 0.4;                 // semi-major, the auxiliary circle's radius
    const b = a * Math.sqrt(1 - e * e);             // the ellipse's semi-minor
    const foc = a * e;                              // focus offset (the sun)

    // the body's clock: mean anomaly uniform; a drop re-sets it
    const period = 6 * (1 + c.full);
    let M = TAU * (t / period);
    if (d) M += d.n * 2.3;
    const E = keplerE(M, e);
    // the construction: the point on the auxiliary circle at eccentric anomaly E
    const Qx = cx + a * Math.cos(E), Qy = cy - a * Math.sin(E);     // on the circle
    const Px = cx + a * Math.cos(E), Py = cy - b * Math.sin(E);     // on the ellipse
    // the sun at the focus
    const Fx = cx + foc, Fy = cy;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineJoin = ctx.lineCap = "round";

    // the auxiliary circle and the inscribed ellipse
    ctx.strokeStyle = `rgba(255,246,232,${0.10 + 0.08 * c.mid})`;
    ctx.lineWidth = 1;
    ctx.beginPath(); ctx.arc(cx, cy, a, 0, TAU); ctx.stroke();
    ctx.strokeStyle = `rgba(255,248,240,${0.22 + 0.18 * c.high})`;
    ctx.lineWidth = 1.3 + 1.2 * c.high;
    ctx.beginPath(); ctx.ellipse(cx, cy, a, b, 0, 0, TAU); ctx.stroke();

    // the major axis and the centre mark
    ctx.strokeStyle = `rgba(255,246,232,${0.10})`;
    ctx.lineWidth = 0.7;
    ctx.beginPath(); ctx.moveTo(cx - a, cy); ctx.lineTo(cx + a, cy); ctx.stroke();

    // the construction: the perpendicular from the circle point Q down to the
    // orbit point P, the radius from the centre to Q, and the radius vector
    // from the sun (focus) to the body P — the three lines of the diagram
    ctx.strokeStyle = `rgba(255,250,244,${0.3 + 0.28 * c.high})`;
    ctx.lineWidth = 1.1 + c.high;
    ctx.beginPath(); ctx.moveTo(Qx, Qy); ctx.lineTo(Px, Py); ctx.stroke();           // the squash line
    ctx.strokeStyle = `rgba(255,248,238,${0.2 + 0.16 * c.mid})`;
    ctx.beginPath(); ctx.moveTo(cx, cy); ctx.lineTo(Qx, Qy); ctx.stroke();           // centre to circle
    ctx.strokeStyle = `rgba(255,251,246,${0.36 + 0.3 * beat})`;
    ctx.lineWidth = 1.4 + 1.2 * beat;
    ctx.beginPath(); ctx.moveTo(Fx, Fy); ctx.lineTo(Px, Py); ctx.stroke();           // the radius vector

    // the eccentric-anomaly arc on the circle (from periapsis round to Q)
    ctx.strokeStyle = `rgba(255,250,242,${0.22 + 0.2 * c.mid})`;
    ctx.lineWidth = 1.2;
    ctx.beginPath(); ctx.arc(cx, cy, a * 0.9, -0, -E, true); ctx.stroke();

    // the sun at the focus, flaring at periapsis (when the body passes E=0)
    const peri = Math.exp(-Math.pow(Math.sin(E / 2), 2) / 0.03);
    const sg = ctx.createRadialGradient(Fx, Fy, 0, Fx, Fy, 8 + 7 * beat + 6 * peri);
    sg.addColorStop(0, `rgba(255,255,248,${0.55 + 0.4 * beat + 0.3 * peri})`);
    sg.addColorStop(1, "rgba(255,240,220,0)");
    ctx.fillStyle = sg;
    ctx.beginPath(); ctx.arc(Fx, Fy, 8 + 7 * beat + 6 * peri, 0, TAU); ctx.fill();

    // the circle point Q (faint) and the body P (bright), joined by the squash
    ctx.fillStyle = `rgba(255,248,238,${0.35 + 0.2 * c.mid})`;
    ctx.beginPath(); ctx.arc(Qx, Qy, 2.5 + c.high, 0, TAU); ctx.fill();
    const pr = 3.2 + 2.4 * c.full + 2.4 * beat;
    const g = ctx.createRadialGradient(Px, Py, 0, Px, Py, pr * 3);
    g.addColorStop(0, `rgba(255,255,250,${0.6 + 0.4 * beat})`);
    g.addColorStop(1, "rgba(255,240,220,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(Px, Py, pr * 3, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
