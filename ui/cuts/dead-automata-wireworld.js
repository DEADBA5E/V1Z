// dead-automata-wireworld — Wireworld, electrons racing along the track's
// bands.
//
// Wireworld is a cellular automaton of wires and electrons: copper carries a
// signal, an electron head advances along it, its tail behind, and a copper
// cell fires when one or two heads touch it. Here a bank of wire traces runs
// across the frame, one per band — the lows along the bottom, the highs on
// top — and every beat fires an electron down each trace whose band is loud.
// The traces are faint copper, the electrons bright, so the scene shows
// through; the bass is how fast the electrons race, and a drop fires a wave of
// electrons down every trace at once.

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

const CON = 1, HEAD = 2, TAIL = 3;
const TRACES = 12;

let cols = 0, rows = 0, cell = 0, cur = null, next = null, traceRows = [];
let px = null, dish = null, last = -1, owed = 0, seededFor = -1, lastBeat = -1;

function seed() {
  cur.fill(0);
  traceRows = [];
  for (let k = 0; k < TRACES; k++) {
    const y = Math.floor(rows * (0.14 + (0.72 * k) / (TRACES - 1)));
    traceRows.push(y);
    for (let x = Math.floor(cols * 0.06); x <= Math.floor(cols * 0.94); x++) cur[y * cols + x] = CON;
  }
  lastBeat = -1;
}

function fireTrace(y, band) {
  const r = rng((y * 31 + (band * 1000) | 0) | 0);
  // a head with its tail behind, so it runs one way along the trace
  const count = 2 + Math.floor(band * 4);
  for (let k = 0; k < count; k++) {
    const x = Math.floor(cols * (0.08 + 0.86 * r()));
    const i = y * cols + x;
    if (cur[i] === CON) { cur[i] = HEAD; cur[i - 1] = TAIL; }
  }
}

function stepWire() {
  for (let y = 0; y < rows; y++) {
    const up = (y === 0 ? rows - 1 : y - 1) * cols, mid = y * cols, dn = (y === rows - 1 ? 0 : y + 1) * cols;
    for (let x = 0; x < cols; x++) {
      const lf = x === 0 ? cols - 1 : x - 1, rt = x === cols - 1 ? 0 : x + 1;
      const i = mid + x, v = cur[i];
      if (v === HEAD) next[i] = TAIL;
      else if (v === TAIL) next[i] = CON;
      else if (v === CON) {
        const n = (cur[up + lf] === HEAD) + (cur[up + x] === HEAD) + (cur[up + rt] === HEAD) + (cur[mid + lf] === HEAD) + (cur[mid + rt] === HEAD) + (cur[dn + lf] === HEAD) + (cur[dn + x] === HEAD) + (cur[dn + rt] === HEAD);
        next[i] = (n === 1 || n === 2) ? HEAD : CON;
      } else next[i] = 0;
    }
  }
  [cur, next] = [next, cur];
}

export default {
  name: "dead-automata-wireworld",
  about: "Wireworld: electrons racing along one copper trace per band; each beat fires the loud bands, a drop fires them all",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const drop = dropIndex(r, t);

    const newCell = Math.max(3, Math.min(6, Math.round(Math.min(w, h) / 160)));
    const newCols = Math.max(24, Math.floor(w / newCell)), newRows = Math.max(24, Math.floor(h / newCell));
    if (newCell !== cell || newCols !== cols || newRows !== rows) {
      cell = newCell; cols = newCols; rows = newRows;
      cur = new Uint8Array(cols * rows); next = new Uint8Array(cols * rows);
      last = -1; seededFor = -1;
      if (dish) { dish.width = cols; dish.height = rows; }
    }
    if (last < 0 || t < last || t - last > 2 || drop !== seededFor) {
      seed();
      seededFor = drop;
      const since = Math.max(0, t - (drop >= 0 ? r.moments[drop].t : 0));
      const steps = Math.min(900, Math.floor(since * (40 + 30 * c.low)));
      for (let s = 0; s < steps; s++) {
        stepWire();
        // a steady rain of electrons so the traces are never empty
        if (s % 8 === 0) {
          for (let k = 0; k < TRACES; k++) {
            const band = k < TRACES / 3 ? 0.6 : k < (2 * TRACES) / 3 ? 0.5 : 0.4;
            if (Math.random() < 0.5) fireTrace(traceRows[k], band);
          }
        }
      }
      lastBeat = -1;
      owed = 0;
    } else {
      owed += (t - last) * (40 + 30 * c.low);
    }
    last = t;
    let n = Math.min(owed | 0, 16);
    owed = Math.min(owed - n, 4);
    while (n-- > 0) {
      stepWire();
      if ((n & 7) === 0) {
        for (let k = 0; k < TRACES; k++) {
          const band = k < TRACES / 3 ? c.low : k < (2 * TRACES) / 3 ? c.mid : c.high;
          if (Math.random() < 0.4) fireTrace(traceRows[k], band);
        }
      }
    }

    // each beat fires the loud traces; a drop fires them all
    if (c.beat !== lastBeat) {
      lastBeat = c.beat;
      for (let k = 0; k < TRACES; k++) {
        const band = k < TRACES / 3 ? c.low : k < (2 * TRACES) / 3 ? c.mid : c.high;
        if (drop >= 0 && t - r.moments[drop].t < 60 / r.bpm) fireTrace(traceRows[k], 1);
        else if (band > 0.35) fireTrace(traceRows[k], band);
      }
    }

    if (!dish) {
      dish = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(cols, rows) : Object.assign(document.createElement("canvas"), { width: cols, height: rows });
      px = dish.getContext("2d").createImageData(cols, rows);
    }
    const d = px.data;
    for (let i = 0, o = 0; i < cols * rows; i++, o += 4) {
      const v = cur[i];
      if (v === HEAD) {
        d[o] = 255; d[o + 1] = 252; d[o + 2] = 246; d[o + 3] = 255 * 0.9;
      } else if (v === TAIL) {
        d[o] = 255; d[o + 1] = 250; d[o + 2] = 240; d[o + 3] = 255 * 0.34;
      } else if (v === CON) {
        d[o] = 255; d[o + 1] = 252; d[o + 2] = 246; d[o + 3] = 255 * 0.10;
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
