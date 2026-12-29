// dead-automata-fire — a forest fire, sweeping the frame and regrowing.
//
// A forest-fire cellular automaton: trees catch from a burning neighbour, burn
// to embers, embers fall to ash, and from the ash new trees slowly grow. The
// fire front is drawn bright — a rough, self-affine line of light moving
// through the scene — its embers faint behind it, the trees a dim field, and
// the ash transparent so the scene shows through the burn. The bass is how hot
// the fire runs, the beat flares the front, and a drop strikes fresh fire in
// several places at once.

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

const TREE = 1, FIRE = 2, EMBER = 3;

let cols = 0, rows = 0, cell = 0, cur = null, next = null;
let px = null, dish = null, last = -1, owed = 0, seededFor = -1;

function igniteLine(y) {
  const r = rng(y + 1);
  for (let x = 0; x < cols; x++) if (cur[y * cols + x] === TREE && r() < 0.5) cur[y * cols + x] = FIRE;
}

function seed(drop) {
  const r = rng(drop + 1);
  for (let i = 0; i < cols * rows; i++) cur[i] = r() < 0.7 ? TREE : 0;
  // a fire line near the bottom, so it sweeps upward
  igniteLine(Math.floor(rows * 0.85));
  if (drop >= 0) igniteLine(Math.floor(rows * 0.5));
}

function stepFire(regrow, strikes) {
  for (let y = 0; y < rows; y++) {
    const up = (y === 0 ? rows - 1 : y - 1) * cols, mid = y * cols, dn = (y === rows - 1 ? 0 : y + 1) * cols;
    for (let x = 0; x < cols; x++) {
      const lf = x === 0 ? cols - 1 : x - 1, rt = x === cols - 1 ? 0 : x + 1;
      const i = mid + x, v = cur[i];
      if (v === FIRE) next[i] = EMBER;
      else if (v === EMBER) next[i] = 0;
      else if (v === TREE) {
        const f = cur[up + lf] === FIRE || cur[up + x] === FIRE || cur[up + rt] === FIRE || cur[mid + lf] === FIRE || cur[mid + rt] === FIRE || cur[dn + lf] === FIRE || cur[dn + x] === FIRE || cur[dn + rt] === FIRE;
        next[i] = f ? FIRE : TREE;
      } else {
        next[i] = Math.random() < regrow ? TREE : 0;
      }
    }
  }
  [cur, next] = [next, cur];
  // lightning: the bass strikes short fire lines across the forest
  for (let k = 0; k < strikes; k++) {
    const y = Math.floor(Math.random() * rows);
    const x = Math.floor(Math.random() * cols);
    for (let q = 0; q < 8; q++) {
      const xx = (x + q) % cols;
      if (cur[y * cols + xx] === TREE) cur[y * cols + xx] = FIRE;
    }
  }
}

export default {
  name: "dead-automata-fire",
  about: "a forest fire: trees catch, burn, fall to ash, and regrow, the fire front a rough line of light; the bass its heat, a drop strikes fresh fire",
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
      const steps = Math.min(700, Math.floor(since * (10 + 6 * c.low)));
      for (let s = 0; s < steps; s++) stepFire(0.035, 1 + Math.floor(2 * c.low));
      owed = 0;
    } else {
      owed += (t - last) * (10 + 6 * c.low);
    }
    last = t;
    let n = Math.min(owed | 0, 18);
    owed = Math.min(owed - n, 2);
    while (n-- > 0) stepFire(0.035, 1 + Math.floor(2 * c.low));

    if (!dish) {
      dish = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(cols, rows) : Object.assign(document.createElement("canvas"), { width: cols, height: rows });
      px = dish.getContext("2d").createImageData(cols, rows);
    }
    const d = px.data;
    const strike = Math.pow(1 - c.phase, 2);
    for (let i = 0, o = 0; i < cols * rows; i++, o += 4) {
      const v = cur[i];
      if (v === FIRE) {
        d[o] = 255; d[o + 1] = 250; d[o + 2] = 238;
        d[o + 3] = 255 * (0.55 + 0.42 * strike);
      } else if (v === EMBER) {
        d[o] = 255; d[o + 1] = 240; d[o + 2] = 224;
        d[o + 3] = 255 * 0.28;
      } else if (v === TREE) {
        d[o] = 255; d[o + 1] = 252; d[o + 2] = 246;
        d[o + 3] = 255 * 0.10;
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
