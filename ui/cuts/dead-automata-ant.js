// dead-automata-ant — Langton's ant, walking out a maze of light over the scene.
//
// One ant walks a grid by a rule so simple it seems it must be random — at a
// white square turn left and paint it black, at a black square turn right and
// paint it white — and out of that rule, after ten thousand steps, a straight
// highway emerges. Its whole path is kept as a faint maze, and its recent path
// is a bright thread that fades behind it; the scene shows through everywhere
// else. The bass is how fast it walks, the beat flares the ant itself, and a
// drop sets one more ant walking from a fresh place, so the mazes — and, in
// time, the highways — layer over the scene.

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

function dropIndex(r, t) {
  let n = -1;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") n++;
  }
  return n;
}

function rng(seed) {
  let s = (0x9e3779b9 ^ (seed * 2654435761)) >>> 0;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}

const DIRS = [[0, -1], [1, 0], [0, 1], [-1, 0]]; // N E S W
const TRAIL = 520; // steps of the recent path shown bright
const BINS = 9;

let cols = 0, rows = 0, cell = 0, ants = [], trail = [];
let maze = null, mctx = null, last = -1, owed = 0, seededFor = -1;

function makeAnt(x, y, dir) {
  return { x, y, dir, grid: new Uint8Array(cols * rows), t0: 0 };
}

function runAnt(a, steps, tr) {
  for (let s = 0; s < steps; s++) {
    const i = a.y * cols + a.x;
    const ox = a.x, oy = a.y;
    const x0 = (a.x + 0.5) * cell, y0 = (a.y + 0.5) * cell;
    if (a.grid[i]) { a.dir = (a.dir + 1) & 3; a.grid[i] = 0; }
    else { a.dir = (a.dir + 3) & 3; a.grid[i] = 1; }
    a.x = (a.x + DIRS[a.dir][0] + cols) % cols;
    a.y = (a.y + DIRS[a.dir][1] + rows) % rows;
    const x1 = (a.x + 0.5) * cell, y1 = (a.y + 0.5) * cell;
    const wrapped = Math.abs(a.x - ox) > 1 || Math.abs(a.y - oy) > 1;
    if (mctx && !wrapped) { mctx.beginPath(); mctx.moveTo(x0, y0); mctx.lineTo(x1, y1); mctx.stroke(); }
    tr.push(a.x, a.y);
    if (tr.length > (TRAIL + 1) * 2) tr.splice(0, 2);
  }
}

export default {
  name: "dead-automata-ant",
  about: "Langton's ant: a two-state rule that walks out a maze, then a highway; its path is light, the bass its pace, a drop sets another ant walking",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const drop = dropIndex(r, t);

    const newCell = Math.max(3, Math.min(6, Math.round(Math.min(w, h) / 140)));
    const newCols = Math.floor(w / newCell), newRows = Math.floor(h / newCell);
    if (newCell !== cell || newCols !== cols || newRows !== rows) {
      cell = newCell; cols = newCols; rows = newRows;
      maze = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(w, h) : Object.assign(document.createElement("canvas"), { width: w, height: h });
      mctx = maze.getContext("2d");
      mctx.lineWidth = Math.max(0.6, cell * 0.3);
      mctx.lineCap = "round";
      mctx.strokeStyle = "rgba(255,250,240,0.16)";
      last = -1; seededFor = -1;
    }
    if (last < 0 || t < last || t - last > 2 || drop !== seededFor) {
      mctx.clearRect(0, 0, w, h);
      ants = []; trail = [];
      // ants are seeded at t=0 and at each drop
      const count = 1 + Math.min(drop + 1, 2);
      const rr = rng(drop + 1);
      const drops = r.moments.filter((m) => m.kind === "drop");
      const seedT = [0];
      for (let k = 0; k < count - 1; k++) seedT.push(drops[k].t);
      for (let k = 0; k < count; k++) {
        const x = Math.floor(rr() * cols), y = Math.floor(rr() * rows);
        ants.push(makeAnt(x, y, Math.floor(rr() * 4)));
        trail.push([]);
      }
      for (let k = 0; k < ants.length; k++) {
        const t0 = seedT[k] || 0;
        const steps = Math.min(20000, Math.floor(Math.max(0, t - t0) * (150 + 150 * c.low)));
        runAnt(ants[k], steps, trail[k]);
      }
      seededFor = drop;
      owed = 0;
    } else {
      owed += (t - last) * (150 + 150 * c.low);
    }
    last = t;
    let n = Math.min(owed | 0, 30);
    owed = Math.min(owed - n, 6);
    while (n-- > 0) for (let k = 0; k < ants.length; k++) runAnt(ants[k], 1, trail[k]);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.drawImage(maze, 0, 0, w, h);

    const strike = Math.pow(1 - c.phase, 2);
    const lw = Math.max(0.8, cell * 0.42);
    for (let k = 0; k < ants.length; k++) {
      const tr = trail[k];
      const seg = Math.floor(tr.length / 2) - 1;
      for (let b = 0; b < BINS; b++) {
        const a0 = Math.floor(seg * b / BINS), a1 = Math.floor(seg * (b + 1) / BINS);
        if (a1 <= a0) continue;
        const alpha = 0.05 + 0.62 * Math.pow((b + 1) / BINS, 1.6);
        ctx.strokeStyle = `rgba(255,252,246,${alpha})`;
        ctx.lineWidth = lw * (0.4 + 0.6 * (b + 1) / BINS);
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.beginPath();
        let px = tr[a0 * 2], py = tr[a0 * 2 + 1];
        ctx.moveTo(px * cell + cell / 2, py * cell + cell / 2);
        for (let q = a0 + 1; q <= a1; q++) {
          const qx = tr[q * 2], qy = tr[q * 2 + 1];
          if (Math.abs(qx - px) > 1 || Math.abs(qy - py) > 1) ctx.moveTo(qx * cell + cell / 2, qy * cell + cell / 2);
          else ctx.lineTo(qx * cell + cell / 2, qy * cell + cell / 2);
          px = qx; py = qy;
        }
        ctx.stroke();
      }
    }

    // the ants themselves, flaring on the beat
    for (const a of ants) {
      const x = (a.x + 0.5) * cell, y = (a.y + 0.5) * cell;
      const rad = cell * (1.4 + 1.8 * strike);
      const g = ctx.createRadialGradient(x, y, 0, x, y, rad);
      g.addColorStop(0, `rgba(255,255,252,${0.85 + 0.15 * strike})`);
      g.addColorStop(1, "rgba(255,250,240,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(x, y, rad, 0, Math.PI * 2); ctx.fill();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
