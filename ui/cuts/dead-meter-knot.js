// dead-meter-knot — a torus knot whose winding is the band ratio.
//
// A torus knot: the curve on a torus that winds p times round the long way
// and q times round the short,
//   r(θ) = R + r·cos(q·θ),  (x, y, z) = (r(θ)·cos(p·θ), r(θ)·sin(p·θ), r·sin(q·θ))
// The knot's music is its ratio: the pair (p, q) is picked from a table of
// the knots by the bar, the low band leaning to more turns round, the high
// band to more turns through — so a bass-heavy phrase is a low knot, a
// bright one a high knot. The curve is drawn as a lit wire, projected from a
// slowly tumbling 3-space; its depth dims the far side. The beat pulses the
// wire's thickness; a drop flips the torus inside out (the knot through its
// own centre) and back across the next two bars. Light on nothing.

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
  const barPhase = bar < 0 ? 0 : Math.min(1, (t - bars[bar]) / ((bar + 1 < bars.length ? bars[bar + 1] : bars[bar] + len * (r.beats_per_bar || 4)) - bars[bar]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, bar, phase, barPhase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// the knots, low to high: the unknot's circle, the trefoil, and up
const KNOTS = [[1, 1], [2, 3], [2, 5], [3, 4], [2, 7], [3, 5], [4, 5], [3, 7], [2, 9], [5, 6], [3, 8], [4, 7]];

export default {
  name: "dead-meter-knot",
  about: "a torus knot whose winding is the band ratio: (p,q) picked per bar from the knots, the lows winding round, the highs through, tumbling slowly, a drop turns it inside out",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.46;

    // the knot: per bar, the bands lean it up the table
    const lean = c.low - c.high;
    const ki = Math.max(0, Math.min(KNOTS.length - 1, (Math.max(0, c.bar) + Math.round(lean * 3)) % KNOTS.length));
    const [p, q] = KNOTS[ki];

    // a drop everts the torus over two bars and back
    let evert = 0;
    if (d && d.age < 2 * beatLen) evert = Math.sin(Math.PI * Math.min(1, d.age / (2 * beatLen)));

    // the tumble: a slow turn of the whole, faster with the mids
    const turn = t * (0.12 + 0.25 * c.mid);
    const tiltA = 0.9 + 0.3 * Math.sin(t * 0.07);
    const cosT = Math.cos(tiltA), sinT = Math.sin(tiltA);
    const cosR = Math.cos(turn), sinR = Math.sin(turn);

    // the wire: one polyline round the knot, the far side dimmer
    const STEPS = 300;
    const pts = [];
    let zmin = 1e9, zmax = -1e9;
    for (let i = 0; i <= STEPS; i++) {
      const th = (i / STEPS) * TAU;
      // the torus's own radii; the evert swells r through R and back
      const RR = 1, rr = 0.42 * (1 + 0.6 * evert);
      const rad = RR + rr * Math.cos(q * th);
      let x = rad * Math.cos(p * th), y = rad * Math.sin(p * th), z = rr * Math.sin(q * th);
      // tumble: pitch then yaw
      let y2 = y * cosT - z * sinT, z2 = y * sinT + z * cosT;
      let x2 = x * cosR - y2 * sinR; y2 = x * sinR + y2 * cosR;
      pts.push([x2, y2, z2]);
      if (z2 < zmin) zmin = z2; if (z2 > zmax) zmax = z2;
    }
    const zr = Math.max(1e-6, zmax - zmin);

    // drawn in depth order is overkill for a wire; instead dim by depth in segments
    const SEG = 30;
    const strike = Math.pow(1 - c.phase, 2);
    const glow = d && d.age < beatLen ? Math.pow(1 - d.age / beatLen, 2) : 0;
    for (let s = 0; s < SEG; s++) {
      const i0 = Math.floor((s / SEG) * STEPS), i1 = Math.floor(((s + 1) / SEG) * STEPS);
      const zm = pts[Math.min(STEPS, i1)][2];
      const depth = (zm - zmin) / zr;             // 0 far, 1 near
      ctx.strokeStyle = `rgba(255,250,240,${Math.min(1, (0.22 + 0.65 * depth) * (0.5 + 0.5 * c.full) + 0.35 * glow)})`;
      ctx.lineWidth = Math.max(1, (1.2 + 2.6 * depth) * (1 + 0.5 * strike) * (S / 200));
      ctx.beginPath();
      for (let i = i0; i <= i1; i++) {
        const [x, y] = pts[i];
        const px = cx + x * S * 0.72, py = cy + y * S * 0.72;
        i === i0 ? ctx.moveTo(px, py) : ctx.lineTo(px, py);
      }
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
