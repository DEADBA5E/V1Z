// dead-grid-isometric — an isometric lattice of diamonds, a wave of light
// sweeping across it.
//
// The plane is tiled with the rhombi of an isometric grid: each cell (i, j)
// sits at (cx + (i−j)·a, cy + (i+j)·b) with b = a/2, the 2:1 of a true
// isometric projection, and its four corners are P ± (a, 0) and P ± (0, b).
// A band of light sweeps the lattice along the diagonal i+j, and its
// brightness decays behind the front, so the grid glows in a wave that rolls
// across the floor. The sweep's pace and span follow the full band, the bass
// widens the wave, the kick brightens the front, and a drop lights every
// diamond for a breath. Light on nothing: only the grid lines and the lit
// diamonds are drawn.

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const barPhase = bar < 0 ? 0 : Math.min(1, (t - bars[bar]) / ((bar + 1 < bars.length ? bars[bar + 1] : bars[bar] + len * (r.beats_per_bar || 4)) - bars[bar]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, bar, barPhase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-grid-isometric",
  about: "an isometric lattice of diamonds with a wave of light sweeping it: the full band sets the sweep, the bass widens it, a drop lights every cell",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beat = 60 / r.bpm;
    const bar = beat * (r.beats_per_bar || 4);
    const d = lastDrop(r, t);
    const strike = Math.pow(1 - c.phase, 2);
    const dropGlow = d && d.age < bar ? Math.pow(1 - d.age / bar, 2) : 0;

    const cx = w / 2, cy = h / 2;
    const a = Math.max(18, Math.min(w, h) * 0.055);
    const b = a / 2;
    // how far the diagonal coordinates reach across the visible lattice
    const sweep = Math.ceil(h / (2 * b)) + 1;
    const span = Math.ceil(w / (2 * a)) + Math.ceil(h / (2 * b)) + 2;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the lattice: the two families of edges, each one batched path
    ctx.strokeStyle = `rgba(255,246,236,${0.26 + 0.12 * c.full})`;
    ctx.lineWidth = 1;
    ctx.beginPath();
    // family A (slope +b/a): y = cy + j*b + (x-cx)*0.5
    for (let j = -span; j <= span; j++) {
      const y0 = cy + j * b - cx * 0.5;           // y at x=0
      ctx.moveTo(0, y0);
      ctx.lineTo(w, y0 + w * 0.5);
    }
    // family B (slope -b/a): y = cy + i*b - (x-cx)*0.5
    for (let i = -span; i <= span; i++) {
      const y0 = cy + i * b + cx * 0.5;           // y at x=0
      ctx.moveTo(0, y0);
      ctx.lineTo(w, y0 - w * 0.5);
    }
    ctx.stroke();

    // the wave: a band of light sweeping the diagonal i+j, with a decaying tail
    const lo = -sweep, hi = sweep;
    const sweepPeriod = bar * 2;
    const F = (lo + hi) / 2 + (hi - lo) / 2 * Math.sin(Math.PI * 2 * (t / sweepPeriod) + c.full);
    const sigma = 2.2 + 3.0 * c.low;             // the bass widens the wave

    const paths = [[], [], [], []];
    for (let i = -span; i <= span; i++) {
      for (let j = -span; j <= span; j++) {
        const px = cx + (i - j) * a, py = cy + (i + j) * b;
        if (px < -a || px > w + a || py < -b || py > h + b) continue;
        const dd = i + j - F;
        const g = Math.exp(-(dd * dd) / (2 * sigma * sigma));
        const lvl = g > 0.75 ? 3 : g > 0.45 ? 2 : g > 0.18 ? 1 : 0;
        if (lvl === 0) continue;
        paths[lvl - 1].push(px, py);
      }
    }
    const alphas = [0.16, 0.30, 0.55];
    for (let lvl = 3; lvl >= 1; lvl--) {
      const pts = paths[lvl - 1];
      if (!pts.length) continue;
      const aFill = alphas[lvl - 1] * (0.7 + 0.6 * strike + 0.5 * dropGlow);
      ctx.fillStyle = `rgba(255,252,246,${Math.min(0.75, aFill)})`;
      ctx.beginPath();
      for (let k = 0; k < pts.length; k += 2) {
        const px = pts[k], py = pts[k + 1];
        ctx.moveTo(px + a, py);
        ctx.lineTo(px, py + b);
        ctx.lineTo(px - a, py);
        ctx.lineTo(px, py - b);
        ctx.closePath();
      }
      ctx.fill();
    }

    // a drop lights every diamond's edge for a breath
    if (dropGlow > 0.01) {
      ctx.strokeStyle = `rgba(255,255,250,${0.5 * dropGlow})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      for (let i = -span; i <= span; i++) {
        for (let j = -span; j <= span; j++) {
          const px = cx + (i - j) * a, py = cy + (i + j) * b;
          if (px < -a || px > w + a || py < -b || py > h + b) continue;
          ctx.moveTo(px + a, py); ctx.lineTo(px, py + b); ctx.lineTo(px - a, py); ctx.lineTo(px, py - b); ctx.closePath();
        }
      }
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
