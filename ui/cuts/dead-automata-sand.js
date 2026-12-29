// dead-automata-sand — falling sand, a sandpile that runs itself.
//
// Grains fall straight, and where the pile below them is full they slip
// diagonally left or right; the pile grows to its angle of repose and then
// slides, a little sandpile model of self-organised criticality played in
// light. The bass is the rain — louder pours more grains from the top — and a
// drop flips the hourglass, dumping a wide cascade that fans into dunes and
// avalanches. The grains are bright on nothing, so the scene shows through the
// gaps and the empty sky.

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
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") n++; }
  return n;
}

let s = 0x9e3779b9 >>> 0;
function rand() {
  s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0;
  return s / 4294967296;
}

let cols = 0, rows = 0, cell = 0, grid = null;
let px = null, dish = null, last = -1, owed = 0, seededFor = -1;

function stepSand() {
  // scan bottom-up so a grain falls the whole way in one sweep; the pile
  // rests on the floor (the bottom row), grains stacking to the angle of repose
  for (let y = rows - 1; y >= 0; y--) {
    const base = y * cols;
    for (let x = 0; x < cols; x++) {
      const i = base + x;
      if (!grid[i]) continue;
      if (y === rows - 1) continue; // rests on the floor
      const below = i + cols;
      if (!grid[below]) { grid[below] = 1; grid[i] = 0; continue; }
      const dir = rand() < 0.5 ? -1 : 1;
      if (x + dir >= 0 && x + dir < cols && !grid[below + dir]) { grid[below + dir] = 1; grid[i] = 0; continue; }
      if (x - dir >= 0 && x - dir < cols && !grid[below - dir]) { grid[below - dir] = 1; grid[i] = 0; continue; }
    }
  }
}

function rain(n) {
  // one narrow source near the centre, so the grains heap into a dune
  for (let k = 0; k < n; k++) {
    const x = Math.floor(cols / 2 + (rand() * 2 - 1) * cols * 0.09);
    if (x >= 0 && x < cols && !grid[x]) grid[x] = 1;
  }
}

export default {
  name: "dead-automata-sand",
  about: "falling sand: grains fall and slip to their angle of repose, avalanching — the bass is the rain, a drop flips the hourglass",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const drop = dropIndex(r, t);

    const newCell = Math.max(3, Math.min(6, Math.round(Math.min(w, h) / 150)));
    const newCols = Math.max(24, Math.floor(w / newCell)), newRows = Math.max(24, Math.floor(h / newCell));
    if (newCell !== cell || newCols !== cols || newRows !== rows) {
      cell = newCell; cols = newCols; rows = newRows;
      grid = new Uint8Array(cols * rows);
      last = -1; seededFor = -1;
      if (dish) { dish.width = cols; dish.height = rows; }
    }
    if (last < 0 || t < last || t - last > 2 || drop !== seededFor) {
      grid.fill(0);
      seededFor = drop;
      // a drop flips the hourglass: a broad cascade across the top
      const dt = drop >= 0 ? t - r.moments[drop].t : 0;
      if (dt >= 0 && dt < 2) {
        for (let x = 0; x < cols; x++) if (rand() < 0.55) grid[x] = 1;
      }
      const since = Math.max(0, t - (drop >= 0 ? r.moments[drop].t : 0));
      const steps = Math.min(1600, Math.floor(since * 42));
      for (let sIdx = 0; sIdx < steps; sIdx++) { rain(1 + Math.floor(4 * c.low)); stepSand(); }
      owed = 0;
    } else {
      owed += (t - last) * 42;
    }
    last = t;
    let n = Math.min(owed | 0, 12);
    owed = Math.min(owed - n, 3);
    while (n-- > 0) {
      rain(1 + Math.floor(4 * c.low));
      if (drop >= 0 && t - r.moments[drop].t < 2) {
        for (let x = 0; x < cols; x += 2) if (rand() < 0.5) grid[x] = 1;
      }
      stepSand();
    }

    if (!dish) {
      dish = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(cols, rows) : Object.assign(document.createElement("canvas"), { width: cols, height: rows });
      px = dish.getContext("2d").createImageData(cols, rows);
    }
    const d = px.data;
    const strike = Math.pow(1 - c.phase, 2);
    for (let i = 0, o = 0; i < cols * rows; i++, o += 4) {
      if (grid[i]) {
        d[o] = 255; d[o + 1] = 250; d[o + 2] = 240;
        d[o + 3] = 255 * (0.55 + 0.4 * strike);
      } else { d[o + 3] = 0; }
    }
    dish.getContext("2d").putImageData(px, 0, 0);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.imageSmoothingEnabled = false;
    const ox = (w - cols * cell) / 2, oy = (h - rows * cell) / 2;
    ctx.drawImage(dish, ox, oy, cols * cell, rows * cell);
    ctx.globalCompositeOperation = "source-over";
  },
};
