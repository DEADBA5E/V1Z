// dead-nodal-surface — a plate standing in a mode, its whole surface drawn as
// a wire net.
//
// A simply-supported rectangular plate vibrates with displacement
// u(x,y,t) = sin(mπx)·sin(nπy)·cos(ωt): the surface is a net of lines that
// rise and fall, and the grid lines x = k/m and y = l/n never move — the
// plate's nodal lines. Drawn here is that surface, seen at a low angle and
// turning slowly, as a wire mesh; the bright threads laid along the net are
// the nodal lines. The bass picks m, the mids n, the plate swings on the beat;
// a drop strikes a high mode. Light on nothing: only the mesh is drawn.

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
  return { beat: b, bar, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const NX = 20, NY = 13;

export default {
  name: "dead-nodal-surface",
  about: "a rectangular plate's whole displacement drawn as a turning wire net, its nodal lines the bright threads laid flat across it; the bass picks m, the mids n",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.95;

    // the mode: m and n from the bands; a drop strikes a high one
    let m = Math.max(2, Math.min(6, 2 + Math.round(c.low * 4)));
    let n = Math.max(2, Math.min(6, 2 + Math.round(c.mid * 4)));
    let flash = 0;
    if (d && d.age < beat * 2) {
      m = 6; n = 5;
      flash = Math.pow(1 - d.age / (beat * 2), 2);
    }

    // one swing per two beats; a drop makes the plate ring harder
    const omega = TAU * (r.bpm / 60) * 0.5;
    const H = Math.min(w, h) * 0.22 * (0.6 + 0.4 * c.full) * (1 + 1.6 * flash);
    const osc = Math.cos(omega * t);

    // yaw turns the plate; pitch lifts the height into view
    const yaw = t * 0.30;
    const pitch = 0.52;
    const cosA = Math.cos(yaw), sinA = Math.sin(yaw);
    const cosB = Math.cos(pitch), sinB = Math.sin(pitch);
    const project = (X, Y, Z) => {
      const x1 = X * cosA - Y * sinA;
      const y1 = X * sinA + Y * cosA;
      const y2 = y1 * cosB - Z * sinB;
      const z2 = y1 * sinB + Z * cosB;
      return [cx + x1 * S, cy - y2 * S, z2];
    };

    // the grid of displaced points
    const g = new Array(NY + 1);
    for (let iy = 0; iy <= NY; iy++) {
      const Y = iy / NY - 0.5;
      const row = new Array(NX + 1);
      for (let ix = 0; ix <= NX; ix++) {
        const X = ix / NX - 0.5;
        const Z = H * Math.sin(m * Math.PI * (ix / NX)) * Math.sin(n * Math.PI * (iy / NY)) * osc;
        row[ix] = project(X, Y, Z);
      }
      g[iy] = row;
    }

    // the mesh: rows and columns, split front/back by mean depth
    const lines = [];
    for (let iy = 0; iy <= NY; iy++) {
      const pts = []; let dsum = 0;
      for (let ix = 0; ix <= NX; ix++) { pts.push(g[iy][ix]); dsum += g[iy][ix][2]; }
      lines.push([dsum / (NX + 1), pts]);
    }
    for (let ix = 0; ix <= NX; ix++) {
      const pts = []; let dsum = 0;
      for (let iy = 0; iy <= NY; iy++) { pts.push(g[iy][ix]); dsum += g[iy][ix][2]; }
      lines.push([dsum / (NY + 1), pts]);
    }
    const drawLines = (list, a, lw) => {
      ctx.beginPath();
      for (const [, pts] of list) {
        ctx.moveTo(pts[0][0], pts[0][1]);
        for (let i = 1; i < pts.length; i++) ctx.lineTo(pts[i][0], pts[i][1]);
      }
      ctx.strokeStyle = `rgba(255,250,242,${a})`;
      ctx.lineWidth = lw;
      ctx.stroke();
    };
    const back = lines.filter((l) => l[0] < 0);
    const front = lines.filter((l) => l[0] >= 0);
    drawLines(back, 0.11 + 0.04 * c.full, 1.0);
    drawLines(front, 0.20 + 0.06 * c.full, 1.0);

    // the nodal lines, bright and flat on the base plane
    const nodeLines = [];
    for (let k = 1; k < m; k++) {
      const X = k / m - 0.5;
      const pts = [];
      for (let iy = 0; iy <= NY; iy++) pts.push(project(X, iy / NY - 0.5, 0));
      nodeLines.push(pts);
    }
    for (let l = 1; l < n; l++) {
      const Y = l / n - 0.5;
      const pts = [];
      for (let ix = 0; ix <= NX; ix++) pts.push(project(ix / NX - 0.5, Y, 0));
      nodeLines.push(pts);
    }
    const alpha = Math.min(1, 0.55 + 0.45 * strike + 0.3 * flash);
    drawLines(nodeLines.map((pts, i) => [1, pts]), 0.7 * alpha, 1.5);

    ctx.globalCompositeOperation = "source-over";
  },
};
