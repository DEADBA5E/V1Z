// dead-automata-rule110 — Wolfram's Rule 110, the Turing-complete one, drawn as
// a tape scrolling sideways across the frame.
//
// Rule 110 is a one-dimensional cellular automaton that supports computation:
// from any seed it settles into a regular "ether" background, and gliders —
// moving structures that carry information — run through it. Here time flows
// left to right: each generation is a column, the newest at the right and
// brightest, older columns fading left into the scene. It re-seeds on each
// phrase, so a fresh train of gliders is set running each time; the full band
// drives how fast the tape scrolls, the beat pulses the gliders, a drop throws
// a fresh burst across the tape.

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

const RULE110 = [0, 1, 1, 0, 1, 1, 1, 0]; // new = rule[ (l<<2)|(c<<1)|r ]

let cols = 0, rows = 0, cell = 0, head = 0, buf = null;
let px = null, dish = null, last = -1, owed = 0, seededFor = -1;

function seedCol(epoch) {
  buf.fill(0);
  const r = rng(epoch + 1);
  for (let y = 0; y < rows; y++) buf[y] = r() < 0.5 ? 1 : 0; // generation 0: a random column
  head = 1;
}

function step110() {
  const src = (head - 1 + cols) % cols, dst = head;
  for (let y = 0; y < rows; y++) {
    const l = y === 0 ? 0 : buf[src * rows + y - 1];
    const c = buf[src * rows + y];
    const rr = y === rows - 1 ? 0 : buf[src * rows + y + 1];
    buf[dst * rows + y] = RULE110[(l << 2) | (c << 1) | rr];
  }
  head = (head + 1) % cols;
}

export default {
  name: "dead-automata-rule110",
  about: "Wolfram's Rule 110, the Turing-complete rule: a tape scrolling left to right, gliders running through the ether; re-seeded each phrase",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const epoch = momentIndex(r, t);

    const newCell = Math.max(3, Math.min(7, Math.round(Math.min(w, h) / 130)));
    const bandW = w * 0.86, bandH = h * 0.30;
    const newCols = Math.max(16, Math.floor(bandW / newCell));
    const newRows = Math.max(12, Math.floor(bandH / newCell));
    if (newCell !== cell || newCols !== cols || newRows !== rows) {
      cell = newCell; cols = newCols; rows = newRows;
      buf = new Uint8Array(cols * rows);
      last = -1; seededFor = -1;
      if (dish) { dish.width = cols; dish.height = rows; }
    }
    if (last < 0 || t < last || t - last > 2 || epoch !== seededFor) {
      seedCol(epoch);
      seededFor = epoch;
      const since = Math.max(0, t - (epoch > 0 ? r.moments[epoch - 1].t : 0));
      const steps = Math.min(900, Math.floor(since * (5 + 5 * c.full)));
      for (let s = 0; s < steps; s++) step110();
      owed = 0;
    } else {
      owed += (t - last) * (5 + 5 * c.full);
    }
    last = t;
    let n = Math.min(owed | 0, 16);
    owed = Math.min(owed - n, 2);
    while (n-- > 0) step110();

    if (!dish) {
      dish = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(cols, rows) : Object.assign(document.createElement("canvas"), { width: cols, height: rows });
      px = dish.getContext("2d").createImageData(cols, rows);
    }
    const d = px.data;
    const strike = Math.pow(1 - c.phase, 2);
    let surge = 0;
    if (epoch > 0) {
      const m = r.moments[epoch - 1];
      if (m.kind === "drop" && t - m.t < 60 / r.bpm) surge = 1 - (t - m.t) / (60 / r.bpm);
    }
    for (let x = 0; x < cols; x++) {
      const age = cols - 1 - x; // x=0 oldest at left ... x=cols-1 newest at right
      const fade = Math.pow(1 - age / cols, 1.5);
      const recent = age < 10 ? 1 - age / 10 : 0;
      const a = fade * (0.32 + 0.6 * strike * recent + 0.5 * surge * recent);
      const srcBase = ((head + x) % cols) * rows, dstBase = x * rows;
      for (let y = 0; y < rows; y++) {
        if (!buf[srcBase + y]) continue;
        const o = (dstBase + y) * 4;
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
