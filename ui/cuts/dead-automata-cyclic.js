// dead-automata-cyclic — an excitable medium, spiral waves in a discrete dish.
//
// A Greenberg–Hastings cellular automaton: every cell cycles excitable →
// excited → refractory → excitable, and an excitable cell catches fire as soon
// as an excited neighbour touches it. From noise the dish organises itself into
// spiral waves that turn forever without ever freezing — the discrete Belousov–
// Zhabotinsky reaction. Only the excited fronts are drawn bright, their
// refractory wake faint, so the scene shows through the quiet places. The lows
// speed the reaction, the beat flares the fronts, and a drop throws the dish
// back to noise.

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

const K = 8; // states 2..K are the refractory wake

let cols = 0, rows = 0, cell = 0, cur = null, next = null;
let px = null, dish = null, last = -1, owed = 0, seededFor = -1;

function seed(drop) {
  const r = rng(drop + 1);
  for (let i = 0; i < cols * rows; i++) {
    const v = r();
    cur[i] = v < 0.28 ? 1 : v < 0.4 ? 1 + ((r() * (K - 1)) | 0) : 0;
  }
}

function stepCyclic() {
  for (let y = 0; y < rows; y++) {
    const up = (y === 0 ? rows - 1 : y - 1) * cols, mid = y * cols, dn = (y === rows - 1 ? 0 : y + 1) * cols;
    for (let x = 0; x < cols; x++) {
      const lf = x === 0 ? cols - 1 : x - 1, rt = x === cols - 1 ? 0 : x + 1;
      const i = mid + x, v = cur[i];
      if (v === 1) next[i] = 2;
      else if (v >= 2 && v < K) next[i] = v + 1;
      else if (v === K) next[i] = 0;
      else {
        // the Hodgepodge thresholds: one or two infected neighbours fire the
        // cell; none, or too many, leave it still (the upper bound is what
        // keeps the fronts thin and the spirals turning).
        const nn = (cur[up + lf] === 1) + (cur[up + x] === 1) + (cur[up + rt] === 1) + (cur[mid + lf] === 1) + (cur[mid + rt] === 1) + (cur[dn + lf] === 1) + (cur[dn + x] === 1) + (cur[dn + rt] === 1);
        next[i] = (nn >= 1 && nn <= 2) ? 1 : 0;
      }
    }
  }
  [cur, next] = [next, cur];
}

export default {
  name: "dead-automata-cyclic",
  about: "a Greenberg–Hastings excitable medium: cells catch fire and recover, organising noise into spiral waves that never freeze; the lows speed it, a drop re-seeds it",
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
      const steps = Math.min(700, Math.floor(since * (11 + 8 * c.low)));
      for (let s = 0; s < steps; s++) stepCyclic();
      owed = 0;
    } else {
      owed += (t - last) * (11 + 8 * c.low);
    }
    last = t;
    let n = Math.min(owed | 0, 24);
    owed = Math.min(owed - n, 2);
    while (n-- > 0) stepCyclic();

    if (!dish) {
      dish = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(cols, rows) : Object.assign(document.createElement("canvas"), { width: cols, height: rows });
      px = dish.getContext("2d").createImageData(cols, rows);
    }
    const d = px.data;
    const strike = Math.pow(1 - c.phase, 2);
    for (let i = 0, o = 0; i < cols * rows; i++, o += 4) {
      const v = cur[i];
      if (v === 1) {
        d[o] = 255; d[o + 1] = 252; d[o + 2] = 246;
        d[o + 3] = 255 * (0.5 + 0.45 * strike);
      } else if (v >= 2) {
        const w = 1 - (v - 1) / K;
        d[o] = 255; d[o + 1] = 250; d[o + 2] = 240;
        d[o + 3] = 255 * 0.14 * w * w;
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
