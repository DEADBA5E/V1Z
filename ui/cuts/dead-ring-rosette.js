// dead-ring-rosette — one body around another, its perihelion never twice in
// the same place.
//
// A near-Kepler orbit with a perturbation: the ellipse's perihelion advances
// a little every revolution, and the line the body writes is a rosette, its
// petals counted by the precession. The orbit's period is four beats, so
// perihelion passes on the fourth with a kick of light; the mids bend the
// precession; a drop re-casts the orbit on a fresh eccentricity. Only the
// line, the body and the still centre are drawn.

const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats);
  const e = r.energy, hz = e.hz;
  const at = (tt) => {
    const u = Math.max(0, Math.min(e.full.length - 1, tt * hz));
    const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
    return (arr) => arr[i] + (arr[j] - arr[i]) * f;
  };
  const nxt = b + 1 < beats.length ? beats[b + 1] : beats[b] + len;
  return { beat: b, phase: b < 0 ? 0 : Math.min(1, (t - beats[b]) / (nxt - beats[b])), bar: find(bars), low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function dropInfo(r, t) {
  let last = null, count = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { last = m; count++; } }
  return last && { t: last.t, age: t - last.t, count };
}

// the eccentricities a drop cycles the orbit through
const ECCS = [0.30, 0.52, 0.62];

function kepler(M, e) {
  let E = M + e * Math.sin(M);
  for (let k = 0; k < 4; k++) E -= (E - e * Math.sin(E) - M) / (1 - e * Math.cos(E));
  return E;
}

export default {
  name: "dead-ring-rosette",
  about: "a near-Kepler orbit whose perihelion precesses, its trail a rosette; the period is four beats, a drop re-casts the eccentricity",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * 0.40;
    const beatLen = 60 / r.bpm;
    const barLen = beatLen * (r.beats_per_bar || 4);
    const T = 4 * beatLen;            // one orbit in four beats
    const n = TAU / T;
    const d = dropInfo(r, t);

    // the eccentricity: set by the last drop, blended over a bar
    let e = ECCS[(d ? d.count : 0) % 3];
    if (d && d.age < barLen) {
      const u = Math.max(0, d.age / barLen);
      const s = u * u * (3 - 2 * u);
      e = ECCS[(d.count - 1 + 3) % 3] + (ECCS[d.count % 3] - ECCS[(d.count - 1 + 3) % 3]) * s;
    }
    e *= 1 + 0.08 * (c.mid - 0.5);

    // the precession: a slow drift round the centre
    const preAt = (tt) => TAU * 0.115 * (tt / T) + 0.25 * Math.sin(TAU * tt / 53);

    const a = R * 0.72;               // the semi-major axis
    const p = a * (1 - e * e);
    const pointAt = (tt, out) => {
      const M = (n * tt) % TAU;
      const E = kepler(M, e);
      const nu = 2 * Math.atan2(Math.sqrt(1 + e) * Math.sin(E / 2), Math.sqrt(1 - e) * Math.cos(E / 2));
      const rr = p / (1 + e * Math.cos(nu));
      const ang = nu + preAt(tt);
      out[0] = cx + rr * Math.cos(ang);
      out[1] = cy + rr * Math.sin(ang);
      return rr;
    };

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the ghost of the current ellipse
    ctx.strokeStyle = "rgba(255,252,246,0.05)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let k = 0; k <= 96; k++) {
      const M = (k / 96) * TAU;
      const E = kepler(M, e);
      const nu = 2 * Math.atan2(Math.sqrt(1 + e) * Math.sin(E / 2), Math.sqrt(1 - e) * Math.cos(E / 2));
      const rr = p / (1 + e * Math.cos(nu));
      const ang = nu + preAt(t);
      const x = cx + rr * Math.cos(ang), y = cy + rr * Math.sin(ang);
      if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.closePath();
    ctx.stroke();

    // the trail: the last two and a bit orbits, in passes of fading light
    const SPAN = 2.3 * T;
    const N = 180, PASSES = 5;
    const pt = [0, 0];
    for (let q = 0; q < PASSES; q++) {
      const k0 = Math.floor((q / PASSES) * N), k1 = Math.ceil(((q + 1) / PASSES) * N);
      ctx.strokeStyle = `rgba(255,253,248,${0.06 + 0.5 * Math.pow((q + 1) / PASSES, 2)})`;
      ctx.lineWidth = 0.9 + 0.9 * ((q + 1) / PASSES);
      ctx.beginPath();
      for (let k = k0; k <= k1; k++) {
        pointAt(t - SPAN + (SPAN * k) / N, pt);
        if (k === k0) ctx.moveTo(pt[0], pt[1]); else ctx.lineTo(pt[0], pt[1]);
      }
      ctx.stroke();
    }

    // the body and its kick of light at perihelion
    const rrNow = pointAt(t, pt);
    const tPeri = Math.floor((n * t) / TAU) * T;
    const ageP = (t - tPeri + T) % T;
    const glow = Math.exp(-ageP / (0.4 * beatLen)) * (0.4 + 0.6 * c.low);
    ctx.fillStyle = `rgba(255,255,250,${0.55 + 0.4 * glow})`;
    ctx.beginPath();
    ctx.arc(pt[0], pt[1], 2.2 + 2.4 * glow, 0, TAU);
    ctx.fill();
    if (glow > 0.06) {
      ctx.strokeStyle = `rgba(255,255,250,${0.5 * glow})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.arc(pt[0], pt[1], 4 + 26 * (1 - glow), 0, TAU);
      ctx.stroke();
    }

    // the still centre
    ctx.fillStyle = "rgba(255,255,250,0.5)";
    ctx.beginPath();
    ctx.arc(cx, cy, 2.4, 0, TAU);
    ctx.fill();
    ctx.strokeStyle = "rgba(255,255,250,0.22)";
    ctx.lineWidth = 0.8;
    ctx.beginPath();
    ctx.moveTo(cx - 7, cy); ctx.lineTo(cx + 7, cy);
    ctx.moveTo(cx, cy - 7); ctx.lineTo(cx, cy + 7);
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
