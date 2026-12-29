// dead-grid-quasicrystal — the pentagrid: five families of parallel lines
// whose crossings are the Penrose tiling.
//
// A quasicrystal has five-fold symmetry, which a crystal cannot, and its
// structure is the pentagrid of de Bruijn: five families of parallel lines,
// their normals five turns apart, with irrational offsets. The dual of this
// grid is the Penrose rhombus tiling — every crossing is a tile — so the grid
// itself is the quasicrystal's skeleton. A phason is the quasicrystal's own
// kind of motion, a shift of the grid's offsets that slides the pattern
// without ever repeating it: here the bass is the phason, so the whole web
// breathes in five-fold steps. The mids turn the grid slowly, the highs
// shimmer the lines, each beat lights a pentagram at the centre, and a drop
// shivers the phason hard. Light on nothing: only the grid lines are drawn.

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  let lo = 0, hi = beats.length;
  while (lo < hi) { const m = (lo + hi) >> 1; if (beats[m] <= t) lo = m + 1; else hi = m; }
  const b = lo - 1;
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const TAU = Math.PI * 2;
const S = 42; // the grid's line spacing, in pixels

export default {
  name: "dead-grid-quasicrystal",
  about: "the pentagrid, a quasicrystal's five-fold web: the bass is its phason (the grid breathes without repeating), the mids turn it, a drop shivers it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);
    const strike = Math.pow(1 - c.phase, 2);
    const dropGlow = d && d.age < beat * 2 ? Math.pow(1 - d.age / (beat * 2), 2) : 0;

    const cx = w / 2, cy = h / 2;
    const diag = Math.sqrt(cx * cx + cy * cy) + S;
    // the grid turns slowly with the mids
    const turn = 0.4 * c.mid * Math.sin(t * 0.5);
    // the phason: five offsets with five-fold phases, the bass its amplitude
    const amp = 0.35 + 1.1 * c.low + 2.2 * dropGlow;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const near = [], far = [];
    for (let k = 0; k < 5; k++) {
      const th = turn + k * TAU / 5;
      const ct = Math.cos(th), st = Math.sin(th);
      const gamma = k / 5 + amp * Math.sin(TAU * 0.4 * t + TAU * k / 5);
      const n0 = Math.ceil((-diag / S) - gamma), n1 = Math.floor((diag / S) - gamma);
      for (let n = n0; n <= n1; n++) {
        const rho = (n + gamma) * S;
        // the closest point on the line to the canvas centre, and the tangent
        const ox = cx + rho * ct, oy = cy + rho * st;
        const tx = -st * diag, ty = ct * diag;
        const seg = [ox - tx, oy - ty, ox + tx, oy + ty];
        (Math.abs(rho) < S * 4 ? near : far).push(seg);
      }
    }

    const aNear = Math.min(1, 0.60 + 0.22 * c.full + 0.3 * dropGlow);
    const aFar = 0.30 + 0.12 * c.full;
    for (const [segs, alpha, lw] of [[far, aFar, 0.7], [near, aNear, 1.1]]) {
      ctx.beginPath();
      for (const [x0, y0, x1, y1] of segs) { ctx.moveTo(x0, y0); ctx.lineTo(x1, y1); }
      ctx.strokeStyle = `rgba(255,250,244,${alpha})`;
      ctx.lineWidth = lw;
      ctx.stroke();
    }

    // a pentagram at the centre, lit by the beat
    ctx.beginPath();
    for (let k = 0; k < 5; k++) {
      const a = -Math.PI / 2 + k * TAU / 5 * 2;   // every second vertex: the star
      const px = cx + (S * 1.5) * Math.cos(a), py = cy + (S * 1.5) * Math.sin(a);
      if (k === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py);
    }
    ctx.closePath();
    ctx.strokeStyle = `rgba(255,255,250,${0.35 + 0.55 * strike})`;
    ctx.lineWidth = 1.4;
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
