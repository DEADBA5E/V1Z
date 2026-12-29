// dead-knot-borromean — the Borromean rings: three circles, no two of them
// linked, yet all three together cannot come apart.
//
// The three rings are round circles cut from one sphere by three planes a
// hundred and twenty degrees apart and the same distance c from the centre —
//   ring k:  |p| = 1  and  n_k · p = c
// with n_0 = (0,0,1), n_1 = (0,−√3/2,−1/2), n_2 = (0,√3/2,−1/2) and c just past
// where the circles separate. The rings are drawn back to front by their
// projected depth, so where one passes through another the nearer arc lies
// over the farther, and the far arcs are dim. The rings tumble slowly with
// the mids and pulse on the beat; a drop opens the rings (c rises, the three
// spread and glow) and they draw back together over two bars. Light on
// nothing.

const TAU = Math.PI * 2;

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
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// the three circle planes: normal, and an orthonormal basis (u, v) in the plane
const NS = [[0, 0, 1], [0, -Math.sqrt(3) / 2, -0.5], [0, Math.sqrt(3) / 2, -0.5]];
const BASES = NS.map(([nx, ny, nz]) => {
  let ux, uy, uz;
  if (Math.abs(nz) < 0.9) { ux = -ny; uy = nx; uz = 0; } else { ux = 0; uy = -nz; uz = ny; }
  const ul = Math.hypot(ux, uy, uz) || 1; ux /= ul; uy /= ul; uz /= ul;
  const vx = ny * uz - nz * uy, vy = nz * ux - nx * uz, vz = nx * uy - ny * ux;
  return [ux, uy, uz, vx, vy, vz];
});

export default {
  name: "dead-knot-borromean",
  about: "the Borromean rings: three circles, no two linked, all three inseparable; drawn back to front and tumbling, the beat pulses them, a drop opens and glows them",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.52;

    let open = 0;
    if (d && d.age < 2 * beat) {
      const k = d.age / (2 * beat);
      open = Math.sin(Math.PI * Math.min(1, k));
    }
    const cc = 0.54 + 0.10 * open;   // the rings spread on a drop

    const turn = t * (0.10 + 0.16 * c.mid);
    const tilt = 0.5 + 0.12 * Math.sin(t * 0.04);
    const cosX = Math.cos(tilt), sinX = Math.sin(tilt);
    const cosY = Math.cos(turn), sinY = Math.sin(turn);
    const R = Math.sqrt(Math.max(0, 1 - cc * cc));

    // project all three rings into segments and sort by depth
    const P = 30;   // segments per ring
    const segs = [];
    for (let ring = 0; ring < 3; ring++) {
      const [nx, ny, nz] = NS[ring];
      const [ux, uy, uz, vx, vy, vz] = BASES[ring];
      const pts = [];
      for (let i = 0; i <= P; i++) {
        const th = (i / P) * TAU;
        const x = cc * nx + R * (Math.cos(th) * ux + Math.sin(th) * vx);
        const y = cc * ny + R * (Math.cos(th) * uy + Math.sin(th) * vy);
        const z = cc * nz + R * (Math.cos(th) * uz + Math.sin(th) * vz);
        const y1 = y * cosX - z * sinX, z1 = y * sinX + z * cosX;
        pts.push([cx + (x * cosY + z1 * sinY) * S, cy + y1 * S, -x * sinY + z1 * cosY]);
      }
      for (let i = 0; i < P; i++) {
        const a = pts[i], b = pts[i + 1];
        segs.push([a[0], a[1], b[0], b[1], (a[2] + b[2]) / 2]);
      }
    }
    let zmin = 1e9, zmax = -1e9;
    for (const s of segs) { if (s[4] < zmin) zmin = s[4]; if (s[4] > zmax) zmax = s[4]; }
    const zr = Math.max(1e-6, zmax - zmin);
    segs.sort((a, b) => a[4] - b[4]);

    const strike = Math.pow(1 - c.phase, 2);
    const glow = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;

    ctx.globalCompositeOperation = "lighter";
    for (const [x0, y0, x1, y1, z] of segs) {
      const depth = (z - zmin) / zr;
      const alpha = Math.min(1, (0.16 + 0.74 * depth) * (0.6 + 0.4 * c.full) + 0.35 * glow);
      const lw = Math.max(0.8, (1.0 + 2.6 * depth) * (1 + 0.55 * strike) * (S / 200));
      ctx.strokeStyle = `rgba(255,251,245,${alpha})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      ctx.moveTo(x0, y0);
      ctx.lineTo(x1, y1);
      ctx.stroke();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
