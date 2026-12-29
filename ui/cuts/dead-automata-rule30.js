// dead-automata-rule30 — Wolfram's Rule 30, a curtain of chaos descending the
// frame.
//
// One elementary cellular automaton, seeded by a single cell, writes its
// generations as rows: the famous rule, aperiodic on its right edge and a
// rampart of triangles on its left. The curtain hangs in the middle of the
// frame, newest row at the bottom and brightest, older rows fading to nothing,
// so the scene shows through everywhere else. It re-seeds on each phrase, so
// the triangle grows with the music and the highs drive how fast the
// generations turn; a drop re-seeds it hard and lets the leading edge surge.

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

function momentIndex(r, t) {
  let n = 0;
  for (const m of r.moments) { if (m.t > t) break; n++; }
  return n;
}

function rng(seed) {
  let s = (0x9e3779b9 ^ (seed * 2654435761)) >>> 0;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}

const RULE30 = [0, 1, 1, 1, 1, 0, 0, 0]; // new = rule[ (l<<2)|(c<<1)|r ]

let cols = 0, rows = 0, cell = 0, head = 0, buf = null;
let px = null, dish = null, last = -1, owed = 0, seededFor = -1;

function seedRow(epoch) {
  buf.fill(0);
  const r = rng(epoch + 1);
  buf[Math.floor(r() * cols)] = 1; // generation 0: one cell in a fresh place
  head = 1;
}

function step30() {
  const src = (head - 1 + rows) % rows, dst = head;
  for (let x = 0; x < cols; x++) {
    const l = x === 0 ? 0 : buf[src * cols + x - 1];
    const c = buf[src * cols + x];
    const rr = x === cols - 1 ? 0 : buf[src * cols + x + 1];
    buf[dst * cols + x] = RULE30[(l << 2) | (c << 1) | rr];
  }
  head = (head + 1) % rows;
}

export default {
  name: "dead-automata-rule30",
  about: "Wolfram's Rule 30: one cell writes a curtain of chaos, aperiodic on its right edge; re-seeded each phrase, the highs turn the generations",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const epoch = momentIndex(r, t);

    const newCell = Math.max(3, Math.min(7, Math.round(Math.min(w, h) / 130)));
    const bandW = w * 0.62, bandH = h * 0.78;
    const newCols = Math.max(16, Math.floor(bandW / newCell));
    const newRows = Math.max(24, Math.floor(bandH / newCell));
    if (newCell !== cell || newCols !== cols || newRows !== rows) {
      cell = newCell; cols = newCols; rows = newRows;
      buf = new Uint8Array(cols * rows);
      last = -1; seededFor = -1;
      if (dish) { dish.width = cols; dish.height = rows; }
    }
    if (last < 0 || t < last || t - last > 2 || epoch !== seededFor) {
      seedRow(epoch);
      seededFor = epoch;
      const since = Math.max(0, t - (epoch > 0 ? r.moments[epoch - 1].t : 0));
      const steps = Math.min(900, Math.floor(since * (5 + 4 * c.high)));
      for (let s = 0; s < steps; s++) step30();
      owed = 0;
    } else {
      owed += (t - last) * (5 + 4 * c.high);
    }
    last = t;
    let n = Math.min(owed | 0, 16);
    owed = Math.min(owed - n, 2);
    while (n-- > 0) step30();

    if (!dish) {
      dish = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(cols, rows) : Object.assign(document.createElement("canvas"), { width: cols, height: rows });
      px = dish.getContext("2d").createImageData(cols, rows);
    }
    const d = px.data;
    const strike = Math.pow(1 - c.phase, 2);
    // a drop (the last moment) also flares the whole leading edge for a beat
    let surge = 0;
    if (epoch > 0) {
      const m = r.moments[epoch - 1];
      if (m.kind === "drop" && t - m.t < 60 / r.bpm) surge = 1 - (t - m.t) / (60 / r.bpm);
    }
    for (let y = 0; y < rows; y++) {
      const age = rows - 1 - y; // y=0 oldest at top ... y=rows-1 newest at bottom
      const fade = Math.pow(1 - age / rows, 1.5);
      const recent = age < 10 ? 1 - age / 10 : 0;
      const a = fade * (0.30 + 0.6 * strike * recent + 0.5 * surge * recent);
      const srcBase = ((head + y) % rows) * cols, dstBase = y * cols;
      for (let x = 0; x < cols; x++) {
        if (!buf[srcBase + x]) continue;
        const o = (dstBase + x) * 4;
        d[o] = 255; d[o + 1] = 250; d[o + 2] = 240; d[o + 3] = Math.min(255, a * 255);
      }
    }
    dish.getContext("2d").putImageData(px, 0, 0);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    const bx = (w - bandW) / 2, by = (h - bandH) / 2;
    ctx.drawImage(dish, bx, by, bandW, bandH);
    ctx.globalCompositeOperation = "source-over";
  },
};
