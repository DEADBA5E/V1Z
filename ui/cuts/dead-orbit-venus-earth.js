// dead-orbit-venus-earth — the Rose of Venus: the pentagram Venus draws around
// the Earth over eight years.
//
// Venus laps the Sun thirteen times to the Earth's eight — a 13:8 commensurability
// — so, seen from the Earth, Venus comes back to the same place in the sky after
// eight years. Its geocentric path is the difference of two circles, Venus's
// position less the Earth's: x = R_v cos(13θ/8) − R_e cos θ, y = R_v sin(13θ/8)
// − R_e sin θ, with R_v = 0.723 AU and R_e = 1 AU. The retrograde loops — where
// Venus runs backwards in the sky — number 13 − 8 = 5, so the curve closes into
// a five-petalled rose: the pentagram of Venus the Maya and the astronomers knew.
// Drawn here as one thread with the Earth at its heart. The lows widen the rose,
// the highs sharpen the pen, every beat a knot of light at the pen's tip, a drop
// turns the rose by one petal. Light on nothing: the dark between the petals
// stays transparent.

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

// The geocentric position of Venus: Venus's heliocentric place minus the Earth's.
// One full 8-year cycle is θ ∈ [0, 16π]; the curve closes on itself and its five
// retrograde loops make the pentagram.
const RV = 0.723, RE = 1, K = 13 / 8, CYCLE = 16 * Math.PI;
function venus(th) {
  return [RV * Math.cos(K * th) - RE * Math.cos(th), RV * Math.sin(K * th) - RE * Math.sin(th)];
}

export default {
  name: "dead-orbit-venus-earth",
  about: "the Rose of Venus: the five-petalled pentagram Venus traces around the Earth over eight years (13:8), Earth at its heart; the beat knots the pen, a drop turns the rose",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const cx = w / 2, cy = h / 2;
    const beat = Math.pow(1 - c.phase, 2);

    // the rose turns by one petal (a fifth of a turn) at each drop
    const turn = (d ? d.n : 0) * (TAU / 5) + (d && d.age < 1 ? (TAU / 5) * Math.min(1, d.age) : 0);

    const maxR = RV + RE;                            // furthest reach of the pentagram
    const scale = (Math.min(w, h) * 0.46) / maxR * (0.9 + 0.24 * c.low);

    const P = (th) => { const p = venus(th + turn); return [cx + p[0] * scale, cy + p[1] * scale]; };

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineJoin = ctx.lineCap = "round";

    // the Earth, at the rose's heart
    const eg = ctx.createRadialGradient(cx, cy, 0, cx, cy, 10 + 8 * beat);
    eg.addColorStop(0, `rgba(255,255,250,${0.55 + 0.45 * beat})`);
    eg.addColorStop(1, "rgba(255,240,220,0)");
    ctx.fillStyle = eg;
    ctx.beginPath(); ctx.arc(cx, cy, 10 + 8 * beat, 0, TAU); ctx.fill();

    // the whole pentagram, faint, always present
    const STEPS = 1200;
    ctx.beginPath();
    for (let k = 0; k <= STEPS; k++) {
      const p = P((k / STEPS) * CYCLE);
      k === 0 ? ctx.moveTo(p[0], p[1]) : ctx.lineTo(p[0], p[1]);
    }
    ctx.strokeStyle = `rgba(255,248,238,${0.15 + 0.12 * c.mid})`;
    ctx.lineWidth = 0.9 + 0.8 * c.high;
    ctx.stroke();

    // the pen sweeps the rose once every nine seconds; a bright edge at its tip
    const upTo = CYCLE * ((t / 9) % 1);
    const tail = Math.max(0, upTo - CYCLE * 0.12);
    ctx.beginPath();
    const HSEG = 200;
    for (let k = 0; k <= HSEG; k++) {
      const p = P(tail + (k / HSEG) * (upTo - tail));
      k === 0 ? ctx.moveTo(p[0], p[1]) : ctx.lineTo(p[0], p[1]);
    }
    ctx.strokeStyle = `rgba(255,251,244,${0.4 + 0.3 * c.high})`;
    ctx.lineWidth = 1.8 + 1.8 * c.high;
    ctx.stroke();

    // the pen's knot of light
    const pen = P(upTo);
    const g = ctx.createRadialGradient(pen[0], pen[1], 0, pen[0], pen[1], 14 + 8 * beat);
    g.addColorStop(0, `rgba(255,255,252,${0.6 + 0.4 * beat})`);
    g.addColorStop(1, "rgba(255,240,220,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(pen[0], pen[1], 14 + 8 * beat, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
