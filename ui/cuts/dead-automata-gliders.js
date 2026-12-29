// dead-automata-gliders — Conway's Game of Life, run as a thin constellation of
// glider guns laid over the scene.
//
// Two Gosper guns, one in each corner, fire gliders across a toroidal field; the
// gliders cross in the middle and wrap around. Only the living cells are drawn,
// near-white squares with a soft halo, so the scene shows through everywhere
// else. The bass drives how fast the generations turn; the beat flares the
// cells; a drop clears the board and re-seeds the guns in fresh corners with a
// burst of gliders already in flight.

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
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function dropIndex(r, t) {
  let n = -1;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") n++; }
  return n;
}

function rng(seed) {
  let s = (0x9e3779b9 ^ (seed * 2654435761)) >>> 0;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}

// The Gosper glider gun (period 30), one live cell per [x, y].
const GUN = [
  [24, 0],
  [22, 1], [24, 1],
  [12, 2], [13, 2], [20, 2], [21, 2], [34, 2], [35, 2],
  [11, 3], [15, 3], [20, 3], [21, 3], [34, 3], [35, 3],
  [0, 4], [1, 4], [10, 4], [16, 4], [22, 4], [23, 4],
  [0, 5], [1, 5], [10, 5], [14, 5], [16, 5], [17, 5], [22, 5], [24, 5],
  [10, 6], [16, 6], [24, 6],
  [11, 7], [15, 7],
  [12, 8], [13, 8],
];
const GUN_W = 36, GUN_H = 9;

let cur = null, next = null, cols = 0, rows = 0, cell = 0, ox = 0, oy = 0;
let last = -1, owed = 0, seededFor = -1;

function set(g, x, y) {
  const cx = ((x % cols) + cols) % cols, cy = ((y % rows) + rows) % rows;
  g[cy * cols + cx] = 1;
}

function placeGun(g, x0, y0, flipx, flipy) {
  for (const [x, y] of GUN) {
    set(g, x0 + (flipx ? GUN_W - 1 - x : x), y0 + (flipy ? GUN_H - 1 - y : y));
  }
}

function seed(drop) {
  const r = rng(drop + 1);
  cur.fill(0);
  // two guns in diagonally opposite corners, firing across the field
  placeGun(cur, Math.floor(cols * 0.08), Math.floor(rows * 0.10), false, false);
  placeGun(cur, cols - Math.floor(cols * 0.08) - GUN_W, rows - Math.floor(rows * 0.10) - GUN_H, true, true);
  // a few gliders already in flight, so the frame is never just the two guns
  const glider = [[0, 1], [1, 2], [2, 0], [2, 1], [2, 2]];
  for (let k = 0; k < 5; k++) {
    const gx = Math.floor(cols * (0.2 + 0.6 * r())), gy = Math.floor(rows * (0.2 + 0.6 * r()));
    for (const [dx, dy] of glider) set(cur, gx + dx, gy + dy);
  }
  owed = 0;
}

function stepLife() {
  for (let y = 0; y < rows; y++) {
    const up = (y === 0 ? rows - 1 : y - 1) * cols, mid = y * cols, dn = (y === rows - 1 ? 0 : y + 1) * cols;
    for (let x = 0; x < cols; x++) {
      const lf = x === 0 ? cols - 1 : x - 1, rt = x === cols - 1 ? 0 : x + 1;
      const n = cur[up + lf] + cur[up + x] + cur[up + rt] + cur[mid + lf] + cur[mid + rt] + cur[dn + lf] + cur[dn + x] + cur[dn + rt];
      const i = mid + x, a = cur[i];
      next[i] = a ? (n === 2 || n === 3 ? 1 : 0) : (n === 3 ? 1 : 0);
    }
  }
  [cur, next] = [next, cur];
}

export default {
  name: "dead-automata-gliders",
  about: "Conway's Game of Life: two Gosper guns fire gliders that cross and wrap a toroidal field; the bass turns the generations, a drop re-seeds the board",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const drop = dropIndex(r, t);

    const newCell = Math.max(5, Math.min(11, Math.round(Math.min(w, h) / 72)));
    const newCols = Math.floor(w / newCell), newRows = Math.floor(h / newCell);
    if (newCell !== cell || newCols !== cols || newRows !== rows) {
      cell = newCell; cols = newCols; rows = newRows;
      cur = new Uint8Array(cols * rows); next = new Uint8Array(cols * rows);
      ox = (w - cols * cell) / 2; oy = (h - rows * cell) / 2;
      last = -1; seededFor = -1;
    }
    if (last < 0 || t < last || t - last > 2 || drop !== seededFor) {
      seed(drop);
      seededFor = drop;
      owed = 0;
    } else {
      owed += (t - last) * (6 + 9 * c.low);
    }
    last = t;
    let n = Math.min(owed | 0, 24);
    owed = Math.min(owed - n, 2);
    while (n-- > 0) stepLife();

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const strike = Math.pow(1 - c.phase, 2);
    // a drop throws a brief, soft halo around each corner where a gun sits
    if (drop >= 0) {
      const d = r.moments[drop];
      if (d && t - d.t < 0.5) {
        const flash = Math.max(0, 1 - (t - d.t) / 0.5);
        const R = cell * 6;
        for (const [px, py] of [[cols * 0.14, rows * 0.15], [cols * 0.86, rows * 0.85]]) {
          const g = ctx.createRadialGradient(ox + px * cell, oy + py * cell, 0, ox + px * cell, oy + py * cell, R);
          g.addColorStop(0, `rgba(255,255,250,${0.5 * flash})`);
          g.addColorStop(1, "rgba(255,250,240,0)");
          ctx.fillStyle = g;
          ctx.beginPath(); ctx.arc(ox + px * cell, oy + py * cell, R, 0, TAU); ctx.fill();
        }
      }
    }

    const s = cell * 0.5, gap = cell * 0.08;
    const haloA = 0.20 + 0.25 * strike, coreA = 0.55 + 0.4 * strike;
    // halo pass: one soft larger square behind every cell
    ctx.fillStyle = `rgba(255,250,240,${haloA})`;
    ctx.beginPath();
    for (let y = 0; y < rows; y++) {
      const base = y * cols;
      for (let x = 0; x < cols; x++) {
        if (!cur[base + x]) continue;
        ctx.rect(ox + x * cell - gap, oy + y * cell - gap, cell + gap * 2, cell + gap * 2);
      }
    }
    ctx.fill();
    // core pass: the crisp square
    ctx.fillStyle = `rgba(255,255,252,${coreA})`;
    ctx.beginPath();
    for (let y = 0; y < rows; y++) {
      const base = y * cols;
      for (let x = 0; x < cols; x++) {
        if (!cur[base + x]) continue;
        ctx.rect(ox + x * cell + s - s * 0.4, oy + y * cell + s - s * 0.4, cell * 0.8, cell * 0.8);
      }
    }
    ctx.fill();
    ctx.globalCompositeOperation = "source-over";
  },
};
