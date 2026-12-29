// dead-ring-saturn — a plane of rings in Kepler shear: every ringlet's
// grains run at the local orbital rate, the inner lapping the outer.
//
// Forty-odd ringlets, each a stream of grains dashed at its own angular
// velocity, Ω ∝ r^−3/2 by the third law, with Cassini's division kept dark.
// On every beat a spoke lights — a radial brightening that the shear smears
// into a wedge as it dies, as the real spokes are smeared. A drop surges the
// whole disc and sends a brightening front rolling inward. The lows fatten
// the grains, the highs set their glint.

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

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

// the ringlets: radii and dashes fixed, with Cassini's division and the
// Encke gap left dark
const RINGLETS = (() => {
  const out = [];
  let u = 0.03;
  while (u < 0.985) {
    u += 0.012 + 0.016 * hash(out.length * 3 + 1);
    if (u > 0.58 && u < 0.72) continue;    // Cassini
    if (u > 0.855 && u < 0.885) continue;  // Encke
    out.push({ u, w: 0.7 + 1.3 * hash(out.length * 7 + 2), a: 0.05 + 0.11 * hash(out.length * 5 + 9), g: 0.5 + 0.5 * hash(out.length * 11 + 4) });
  }
  return out;
})();

export default {
  name: "dead-ring-saturn",
  about: "a plane of rings in Kepler shear, every ringlet's grains at the third law's rate; a beat raises a spoke, a drop surges the disc",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h);
    const Rin = S * 0.17, Rout = S * 0.47;
    const beatLen = 60 / r.bpm;
    const barLen = beatLen * (r.beats_per_bar || 4);
    const d = dropInfo(r, t);
    const surge = d ? Math.exp(-Math.max(0, d.age) / barLen) : 0;

    // the third law: the outermost ringlet turns once in four bars
    const omegaOut = TAU / (4 * barLen);
    const K = omegaOut * Math.pow(Rout, 1.5);
    const omega = (rr) => K * Math.pow(rr, -1.5);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // a slight tilt on the whole plane
    ctx.save();
    ctx.translate(cx, cy);
    ctx.scale(1, 0.86);
    ctx.translate(-cx, -cy);

    // the ringlets: grains dashed at their own rate
    for (const g of RINGLETS) {
      const rr = Rin + g.u * (Rout - Rin);
      const circ = TAU * rr;
      const grains = Math.max(24, Math.round(circ / (7 - 2.5 * c.low)));
      const dash = circ / grains;
      ctx.setLineDash([dash * (0.3 + 0.4 * g.g), dash * (0.7 - 0.4 * g.g)]);
      ctx.lineDashOffset = -omega(rr) * t * rr;
      ctx.strokeStyle = `rgba(255,252,244,${g.a * (1 + 1.5 * surge) * (0.75 + 0.5 * c.high)})`;
      ctx.lineWidth = g.w * (1 + 0.4 * c.low);
      ctx.beginPath();
      ctx.arc(cx, cy, rr, 0, TAU);
      ctx.stroke();
    }
    ctx.setLineDash([]);

    // the spokes: one each beat, sheared into a wedge as it dies
    for (let b = Math.max(0, c.beat - 2); b <= c.beat; b++) {
      const born = r.beats[b];
      const age = t - born;
      if (age < 0 || age > 1.6 * beatLen) continue;
      const fade = Math.exp(-age / (0.7 * beatLen));
      const a0 = TAU * hash(b * 5 + 17);
      ctx.strokeStyle = `rgba(255,255,250,${0.32 * fade})`;
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      const STEPS = 9;
      for (let k = 0; k <= STEPS; k++) {
        const rr = Rin + (Rout - Rin) * (0.25 + 0.65 * (k / STEPS));
        const shear = omega(rr) * age;   // the inner end runs ahead
        const x = cx + rr * Math.cos(a0 + shear), y = cy + rr * Math.sin(a0 + shear);
        if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }

    // the drop's brightening front, rolling inward through the plane
    if (d && d.age < 2.4 * beatLen) {
      const k = d.age / (2.4 * beatLen);
      const rr = Rout - k * (Rout - Rin);
      ctx.setLineDash([]);
      ctx.strokeStyle = `rgba(255,255,250,${0.5 * Math.pow(1 - k, 1.6)})`;
      ctx.lineWidth = 2.5 - 1.8 * k;
      ctx.beginPath();
      ctx.arc(cx, cy, rr, 0, TAU);
      ctx.stroke();
    }

    ctx.restore();
    ctx.globalCompositeOperation = "source-over";
  },
};
