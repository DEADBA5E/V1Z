// dead-grid-terrain — a wireframe ridge flying under the camera, a height
// field built from a few interfering waves.
//
// The ground is z(x, y) = Σ aᵢ·sin(kᵢx)·cos(lᵢy) — a smooth landscape of
// rolling ridges, a real standing-wave surface. A camera flies forward over
// it and draws the mesh as a wireframe lattice: the columns run away from
// you, the rows across, and each vertex is projected by
//   x = cx + f·X/Z ,  y = cy + f·(camY − height)/Z.
// The bass raises the hills, the mids add a second, shorter ridge wavelength
// so the ground wrinkles, the highs shimmer it, and the speed is the full
// band. A drop throws the camera up over a tall wave; every beat a bright
// ridge rolls under your feet. Light on nothing: only the lattice lines are
// drawn, dim at the horizon, bright near you.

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

const COLS = 22, ROWS = 26;

export default {
  name: "dead-grid-terrain",
  about: "a wireframe ridge flying under the camera, a height field of interfering waves; the bass raises the hills, the mids wrinkle them, a drop throws you over a tall wave",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);
    const strike = Math.pow(1 - c.phase, 2);
    const dropSurge = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;

    const cx = w / 2, cy = h * 0.34;  // horizon high: the ridge fills the lower frame
    const f = h * 0.72;
    const camY = 1.7;
    const ZN = 1.4, ZF = 34;
    // the camera's advance; a drop throws it forward faster
    const v = 2.2 + 7 * c.full + 9 * dropSurge;
    const scroll = v * t;

    // the landscape: bass raises it, mids add a shorter ridge, highs shimmer
    const A = 0.35 + 1.6 * c.low + 0.9 * dropSurge;
    const k2 = 1.4 + 2.4 * c.mid;      // the mids' wavelength
    const shimmer = 0.35 * c.high * Math.sin(t * (4 + 5 * c.high));

    const xs = new Float32Array(COLS);
    for (let i = 0; i < COLS; i++) xs[i] = (i / (COLS - 1) - 0.5) * 8;  // X in world units
    const zs = new Float32Array(ROWS);
    for (let j = 0; j < ROWS; j++) zs[j] = ZN * Math.pow(ZF / ZN, j / (ROWS - 1));

    // project every vertex once, into a flat grid of [sx, sy, depth]
    const px = new Float32Array(COLS * ROWS), py = new Float32Array(COLS * ROWS);
    for (let j = 0; j < ROWS; j++) {
      const Z = zs[j], wz = Z + scroll;
      for (let i = 0; i < COLS; i++) {
        const X = xs[i];
        const hgt = A * (Math.sin(0.9 * X + 0.3 * wz) * Math.cos(0.7 * wz) + 0.55 * Math.sin(k2 * X + 0.2 * wz) * Math.sin(k2 * wz)) + shimmer * Math.sin(X * 3);
        const sx = cx + f * X / Z;
        const sy = cy + f * (camY - hgt) / Z;
        px[j * COLS + i] = sx; py[j * COLS + i] = sy;
      }
    }

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const base = 0.62 + 0.30 * c.full;
    // rows (constant depth): bright near, dim far
    ctx.beginPath();
    for (let j = 0; j < ROWS; j++) {
      const k = j / (ROWS - 1);               // 0 near, 1 far
      const a = base * Math.pow(1 - k, 1.25) * (1 + 0.5 * strike * (j === 1 ? 1 : 0)) + (j === 0 ? 0.3 * strike : 0);
      for (let i = 0; i < COLS; i++) { const o = j * COLS + i; if (i === 0) ctx.moveTo(px[o], py[o]); else ctx.lineTo(px[o], py[o]); }
      ctx.strokeStyle = `rgba(255,248,240,${Math.min(1, a)})`;
      ctx.lineWidth = j === 0 ? 1.5 : 1.1;
      ctx.stroke();
      ctx.beginPath();
    }
    // columns (constant X): the lattice's depth lines
    ctx.beginPath();
    for (let i = 0; i < COLS; i++) {
      for (let j = 0; j < ROWS; j++) { const o = j * COLS + i; if (j === 0) ctx.moveTo(px[o], py[o]); else ctx.lineTo(px[o], py[o]); }
    }
    ctx.strokeStyle = `rgba(255,250,246,${0.52 + 0.22 * c.full + 0.25 * dropSurge})`;
    ctx.lineWidth = 1.1;
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
