// dead-automata-brains — Brian's Brain, waves of light rolling over the scene.
//
// A three-state cellular automaton: a dead cell is born where exactly two of
// its neighbours are alive, an alive cell dies the next tick, a dying cell
// goes dead the tick after. Seeded with noise, it never settles — wave fronts
// and gliders chase across the field forever. The living cells are drawn
// bright and the dying cells faint, everything else transparent, so the scene
// shows through the troughs. The bass drives how fast it runs, the beat flares
// the freshest fronts, and a drop throws the dish back to noise.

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

function rng(seed) {
  let s = (0x9e3779b9 ^ (seed * 2654435761)) >>> 0;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}

let cols = 0, rows = 0, cell = 0, cur = null, next = null;
let px = null, dish = null, last = -1, owed = 0, seededFor = -1;

function seed(drop) {
  const r = rng(drop + 1);
  for (let i = 0; i < cols * rows; i++) {
    const v = r();
    cur[i] = v < 0.22 ? 2 : v < 0.45 ? 1 : 0;
  }
}

function stepBrains() {
  for (let y = 0; y < rows; y++) {
    const up = (y === 0 ? rows - 1 : y - 1) * cols, mid = y * cols, dn = (y === rows - 1 ? 0 : y + 1) * cols;
    for (let x = 0; x < cols; x++) {
      const lf = x === 0 ? cols - 1 : x - 1, rt = x === cols - 1 ? 0 : x + 1;
      const n = (cur[up + lf] === 2) + (cur[up + x] === 2) + (cur[up + rt] === 2) + (cur[mid + lf] === 2) + (cur[mid + rt] === 2) + (cur[dn + lf] === 2) + (cur[dn + x] === 2) + (cur[dn + rt] === 2);
      const i = mid + x, v = cur[i];
      next[i] = v === 2 ? 1 : v === 1 ? 0 : n === 2 ? 2 : 0;
    }
  }
  [cur, next] = [next, cur];
}

export default {
  name: "dead-automata-brains",
  about: "Brian's Brain: a three-state rule that never settles, wave fronts and gliders forever; the bass runs it, a drop throws it back to noise",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const drop = dropIndex(r, t);

    const newCell = Math.max(4, Math.min(8, Math.round(Math.min(w, h) / 90)));
    const newCols = Math.max(24, Math.floor(w / newCell)), newRows = Math.max(16, Math.floor(h / newCell));
    if (newCell !== cell || newCols !== cols || newRows !== rows) {
      cell = newCell; cols = newCols; rows = newRows;
      cur = new Uint8Array(cols * rows); next = new Uint8Array(cols * rows);
      last = -1; seededFor = -1;
      if (dish) { dish.width = cols; dish.height = rows; }
    }
    if (last < 0 || t < last || t - last > 2 || drop !== seededFor) {
      seed(drop);
      seededFor = drop;
      const since = Math.max(0, t - (drop >= 0 ? r.moments[drop].t : 0));
      const steps = Math.min(700, Math.floor(since * (7 + 5 * c.low)));
      for (let s = 0; s < steps; s++) stepBrains();
      owed = 0;
    } else {
      owed += (t - last) * (7 + 5 * c.low);
    }
    last = t;
    let n = Math.min(owed | 0, 20);
    owed = Math.min(owed - n, 2);
    while (n-- > 0) stepBrains();

    if (!dish) {
      dish = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(cols, rows) : Object.assign(document.createElement("canvas"), { width: cols, height: rows });
      px = dish.getContext("2d").createImageData(cols, rows);
    }
    const d = px.data;
    const strike = Math.pow(1 - c.phase, 2);
    for (let i = 0, o = 0; i < cols * rows; i++, o += 4) {
      const v = cur[i];
      if (v === 2) {
        d[o] = 255; d[o + 1] = 252; d[o + 2] = 246;
        d[o + 3] = 255 * (0.45 + 0.5 * strike);
      } else if (v === 1) {
        d[o] = 255; d[o + 1] = 250; d[o + 2] = 240;
        d[o + 3] = 255 * 0.16;
      } else { d[o + 3] = 0; }
    }
    dish.getContext("2d").putImageData(px, 0, 0);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    const ox = (w - cols * cell) / 2, oy = (h - rows * cell) / 2;
    ctx.drawImage(dish, ox, oy, cols * cell, rows * cell);
    ctx.globalCompositeOperation = "source-over";
  },
};
