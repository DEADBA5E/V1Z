// dead-grid-hyperbolic — a rectangular grid bent into the Poincaré disk.
//
// The upper half-plane {z = x + iy : y > 0} carries the hyperbolic metric, and
// the Cayley transform w = (z − i)/(z + i) carries it to the Poincaré disk:
// the grid's vertical lines become the geodesics (circular arcs through the
// boundary point w = 1) and its horizontal lines become the horocycles (the
// circles tangent to the boundary at the same point). So a plain square grid
// becomes the whole hyperbolic fan. The bass is a boundary translation — the
// geodesics slide through the fan — the mids are a homothety that breathes the
// horocycles in and out, the high band rotates the whole fan around the disk,
// and a drop surges the translation. Light on nothing: only the bent lines.

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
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

const TAU = Math.PI * 2;
const XMAX = 7, DX = 0.6, K = 34, L = 44, N = 15;
const YMIN = 0.05, YMAX = 22;

export default {
  name: "dead-grid-hyperbolic",
  about: "a square grid bent into the Poincaré disk by the Cayley transform: the bass slides its geodesics, the mids breathe its horocycles, the highs turn the fan",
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
    const R = Math.min(w, h) * 0.47;

    // the motion: bass translates (geodesics slide), mids homothety (horocycles
    // breathe), highs rotate the fan, a drop surges the translation
    const shift = (0.5 + 1.6 * c.low) * t + 2.5 * dropGlow;
    const scale = 0.5 + 0.9 * c.mid;
    const rot = TAU * ((t % (bar * 2)) / (bar * 2)) + 0.3 * c.high * Math.sin(t * 2);
    const cosR = Math.cos(rot), sinR = Math.sin(rot);

    const yMin = YMIN * scale, yMax = YMAX * scale;
    const yStep = Math.pow(yMax / yMin, 1 / (K - 1));
    const ys = new Float32Array(K);
    for (let k = 0; k < K; k++) ys[k] = yMin * Math.pow(yStep, k);

    const toDisk = (x, y) => {
      const den = x * x + (y + 1) * (y + 1);
      let u = (x * x + y * y - 1) / den;
      let v = (2 * x) / den;
      const u2 = u * cosR - v * sinR, v2 = u * sinR + v * cosR;
      return [cx + u2 * R, cy - v2 * R];
    };

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const alpha = Math.min(1, 0.68 + 0.24 * c.full + 0.3 * dropGlow);

    // vertical lines x = m·DX − shift: the geodesics, sliding through the fan
    const m0 = Math.ceil((-XMAX + shift) / DX), m1 = Math.floor((XMAX + shift) / DX);
    ctx.beginPath();
    for (let m = m0; m <= m1; m++) {
      const x = m * DX - shift;
      for (let k = 0; k < K; k++) {
        const [sx, sy] = toDisk(x, ys[k]);
        if (k === 0) ctx.moveTo(sx, sy); else ctx.lineTo(sx, sy);
      }
    }
    ctx.strokeStyle = `rgba(255,250,244,${alpha})`;
    ctx.lineWidth = 1.1;
    ctx.stroke();

    // horizontal lines y = const: the horocycles, breathing with the mids
    const hStep = Math.pow(yMax / yMin, 1 / (N - 1));
    ctx.beginPath();
    for (let n = 0; n < N; n++) {
      const y = yMin * Math.pow(hStep, n);
      for (let l = 0; l <= L; l++) {
        const x = -XMAX + (2 * XMAX) * (l / L);
        const [sx, sy] = toDisk(x, y);
        if (l === 0) ctx.moveTo(sx, sy); else ctx.lineTo(sx, sy);
      }
    }
    ctx.strokeStyle = `rgba(255,250,244,${alpha * 0.92})`;
    ctx.lineWidth = 1.1;
    ctx.stroke();

    // the boundary circle, faint, and bright on the beat
    ctx.strokeStyle = `rgba(255,246,236,${0.16 + 0.3 * strike})`;
    ctx.lineWidth = 1;
    ctx.beginPath(); ctx.arc(cx, cy, R, 0, TAU); ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
