// dead-meter-harmonograph — the trace of two damped pendulums, re-struck each beat.
//
// The harmonograph: two pendulums at right angles, one swinging the paper's x,
// one its y, each decaying honestly. The drawn curve is
//   x = A·e^(−λ·τ)·sin(ω₁·τ + φ₁),  y = B·e^(−λ·τ)·sin(ω₂·τ + φ₂)
// over τ from the beat just gone back a few beats, so the figure is a
// Lissajous knot unravelling as it dies. The music sets the frequencies: the
// low band picks ω₁ from a ladder of small integer ratios, the high band ω₂,
// and each bar the rung steps — so the figure is a 3:2, a 5:4, a 4:3 as the
// track moves. The mid band damps it (λ): quiet mids, a long-lived knot. The
// beat strikes it fresh; a drop strikes it hard, slow and bright.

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

// the ladder of ratios the frequencies are picked from: the consonances
const RUNGS = [[1, 1], [2, 1], [3, 2], [4, 3], [5, 4], [5, 3], [7, 4], [7, 5], [3, 1], [4, 1], [5, 2], [7, 2]];

export default {
  name: "dead-meter-harmonograph",
  about: "two damped pendulums traced: a Lissajous knot unravelling as it dies, its ratio set by the bands (3:2, 5:4, 4:3), re-struck each beat, a drop strikes it slow and bright",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beatLen = 60 / r.bpm;
    const d = lastDrop(r, t);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.42;

    // the rung: the bands lean up and down the ladder, quantised by the bar
    const lean = c.low - c.high;
    const rung = Math.max(0, Math.min(RUNGS.length - 1, (Math.max(0, c.bar) + Math.round(lean * 3)) % RUNGS.length));
    const [p, q] = RUNGS[rung];
    // a drop slows the pendulums and brightens them
    const dropSlow = d && d.age < 2 * beatLen ? 1 - 0.45 * Math.pow(1 - d.age / (2 * beatLen), 2) : 1;

    // angular frequencies: a few cycles a beat, in the ratio p:q
    const base = (2 * Math.PI) / (4 * beatLen) * dropSlow;
    const w1 = base * p, w2 = base * q;
    // the phases drift slowly with the mids so the knot turns
    const phi1 = 0.6 * Math.sin(t * 0.11), phi2 = 0.6 * Math.cos(t * 0.09) + Math.PI / 2;
    // the damping: quiet mids ring long, loud mids die fast
    const lambda = (0.25 + 1.5 * c.mid) / (4 * beatLen);

    // the trace: from the last beat back a few beats, unravelling toward the centre
    const BACK = 3.5 * beatLen;
    const STEPS = 460;
    const strike = Math.pow(1 - c.phase, 2);
    const dropGlow = d && d.age < beatLen ? Math.pow(1 - d.age / beatLen, 2) : 0;
    const env = Math.exp(-lambda * BACK);              // the trace's size now (the bob's radius)
    for (let pass = 0; pass < 2; pass++) {
      // two passes: a wide faint one under a thin bright one — light, not fog
      ctx.strokeStyle = pass === 0
        ? `rgba(255,246,230,${0.10 + 0.10 * c.full + 0.18 * dropGlow})`
        : `rgba(255,252,246,${0.35 + 0.35 * c.full + 0.25 * strike + 0.3 * dropGlow})`;
      ctx.lineWidth = pass === 0 ? Math.max(2, 5 * (S / 230)) : Math.max(0.7, 1.4 * (S / 230));
      ctx.beginPath();
      for (let i = 0; i <= STEPS; i++) {
        const tau = (i / STEPS) * BACK;               // time back from now
        const damp = Math.exp(-lambda * (BACK - tau)); // struck BACK ago, dying to now
        const x = S * damp * Math.sin(w1 * tau + phi1);
        const y = S * 0.9 * damp * Math.sin(w2 * tau + phi2);
        const px = cx + x, py = cy + y;
        i === 0 ? ctx.moveTo(px, py) : ctx.lineTo(px, py);
      }
      ctx.stroke();
    }

    // the bob: where the trace head is now, bright on the beat
    const bx = cx + S * Math.sin(w1 * BACK + phi1), by = cy + S * 0.9 * Math.sin(w2 * BACK + phi2);
    const g = ctx.createRadialGradient(bx, by, 0, bx, by, S * 0.06);
    g.addColorStop(0, `rgba(255,255,252,${0.4 + 0.5 * strike})`);
    g.addColorStop(1, "rgba(255,250,240,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(bx, by, S * 0.06, 0, Math.PI * 2); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
