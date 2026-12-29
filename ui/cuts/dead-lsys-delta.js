// dead-lsys-delta — a river building its delta, distributary by distributary.
//
// A river meeting the sea drops its sediment and splits: the mouth chokes on
// its own bar, the flow avulses around it, and the delta fans out as a
// branching network of distributaries. Each channel here is a growing tip
// that seeks open water — it feels the channels already laid and turns away
// from them (the flow slides off the fresh deposits), wanders with a little
// noise, and every so often bifurcates. A split conserves the water: the two
// daughters carry the parent's cross-section between them (w1^2 + w2^2 = w^2,
// the bifurcation law), so the channels narrow toward the coast like real
// deltas. The bass is the discharge: it drives the tips and fattens the
// channels. The mids set the meander. A drop is a flood: a surge of sediment
// and a freshly-carved delta. Light on nothing: only the channels are drawn.

const TIPS_MAX = 60;         // live channel tips at once
const STEPS = 2600;          // growth steps in a full delta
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

// the last drop at or before t; the track's start is the first flood
function lastDrop(r, t) {
  let out = { t: 0, n: 0 };
  let n = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = { t: m.t, n }; } }
  return { ...out, age: t - out.t };
}

function prng(seed) {
  let s = (seed >>> 0) || 1;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}

// --- the delta's growth, simulated once per flood and cached ---
// The sim runs in a unit frame: the river mouth at top centre, the sea below.

let sim = { drop: -1, segs: null };   // segs: flat [x0,y0,x1,y1,width,age01]

function grown(drop) {
  if (sim.drop === drop.n) return sim;
  const rnd = prng((0xde17a ^ (drop.n * 2246822519)) >>> 0);

  // a spatial hash of the deposits, so a tip can feel the channels near it
  const CELL = 0.03;
  const hash = new Map();
  const key = (x, y) => Math.floor(x / CELL) * 4096 + Math.floor(y / CELL);
  const lay = (x, y) => {
    const k = key(x, y);
    let a = hash.get(k);
    if (!a) hash.set(k, a = []);
    a.push(x, y);
  };
  const near = (x, y, r) => {
    let nx = 0, ny = 0, found = 0;
    const c = Math.ceil(r / CELL);
    const gx = Math.floor(x / CELL), gy = Math.floor(y / CELL);
    for (let dy = -c; dy <= c; dy++) for (let dx = -c; dx <= c; dx++) {
      const a = hash.get((gx + dx) * 4096 + (gy + dy));
      if (!a) continue;
      for (let i = 0; i < a.length; i += 2) {
        const ddx = a[i] - x, ddy = a[i + 1] - y, d2 = ddx * ddx + ddy * ddy;
        if (d2 < r * r && d2 > 1e-9) { const d = Math.sqrt(d2); nx += ddx / d; ny += ddy / d; found++; }
      }
    }
    return found ? [nx / found, ny / found, found] : null;
  };

  const segs = [];
  // one river to start: a fat channel heading for the sea
  let tips = [{ x: 0.5, y: -0.02, dir: Math.PI / 2, w: 0.016 }];
  let steps = 0;
  // every tip advances each step, so the whole delta grows together
  while (steps < STEPS && tips.length) {
    const next = [];
    for (const tip of tips) {
      const speed = 0.0055 + tip.w * 0.4;
      // feel the deposits ahead: turn away from what is already laid. A young
      // branch shies hardest from its own parent, which fans the delta out.
      const sense = near(tip.x + Math.cos(tip.dir) * 0.05, tip.y + Math.sin(tip.dir) * 0.05, 0.045);
      if (sense && sense[2] > 0) {
        const [nx, ny] = sense;
        const away = Math.atan2(-ny, -nx);
        let dd = away - tip.dir;
        while (dd > Math.PI) dd -= TAU; while (dd < -Math.PI) dd += TAU;
        tip.dir += dd * 0.22;
      }
      // meander, and only the faintest pull toward the sea: the fan is made by
      // the branches shying from each other, not by the sea calling
      tip.dir += (rnd() - 0.5) * 0.26;
      tip.dir += (Math.PI / 2 - tip.dir) * 0.006;

      const nx2 = tip.x + Math.cos(tip.dir) * speed;
      const ny2 = tip.y + Math.sin(tip.dir) * speed;
      segs.push(tip.x, tip.y, nx2, ny2, tip.w, steps / STEPS);
      lay(tip.x, tip.y);
      tip.x = nx2; tip.y = ny2;
      steps++;

      // bifurcate: the daughters share the cross-section, and narrow. The split
      // throws them wide, and each keeps only a share of the water.
      if (rnd() < 0.03 && tip.w > 0.0034 && tips.length + next.length < TIPS_MAX) {
        const share = 0.35 + rnd() * 0.3;
        const w1 = tip.w * Math.sqrt(share), w2 = tip.w * Math.sqrt(1 - share);
        const spread = 0.6 + rnd() * 0.7;
        const side = rnd() < 0.5 ? 1 : -1;
        next.push({ x: tip.x, y: tip.y, dir: tip.dir + spread * side, w: w2 });
        tip.dir -= spread * side;
        tip.w = w1;
      }
      // a channel dies at the coast, choked thin, or run aground off-frame
      if (tip.y <= 1.05 && tip.x >= 0.01 && tip.x <= 0.99 && tip.w >= 0.0016) next.push(tip);
    }
    tips = next;
  }

  sim = { drop: drop.n, segs: new Float32Array(segs) };
  return sim;
}

export default {
  name: "dead-lsys-delta",
  about: "a river building its delta: distributaries that seek open water and split conserving their cross-section (w1^2+w2^2=w^2); the bass is the discharge, a drop is a flood that re-carves it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const s = grown(d);

    ctx.clearRect(0, 0, w, h);

    // the delta grows over the first two-thirds of the phrase
    const GROW = 20;
    const shown = Math.min(s.segs.length / 6, Math.floor((s.segs.length / 6) * Math.min(1, d.age / GROW)));
    const ink = 0.5 + 0.5 * c.full;

    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    const S = Math.min(w, h * 1.4);
    const ox = (w - S) / 2, oy = h * 0.02 - 0.06 * S;
    const X = (u) => ox + u * S, Y = (v) => oy + v * S;

    // discharge swells every channel a little with the bass
    const swell = 0.75 + 0.6 * c.low;
    // two batched passes: a wide dim underlay, then the bright channels
    for (const [widen, alpha] of [[2.4, 0.1], [1, 0.5]]) {
      ctx.lineWidth = 1;
      ctx.strokeStyle = `rgba(255,251,244,${alpha * ink})`;
      ctx.beginPath();
      let started = false;
      for (let i = 0; i < shown; i++) {
        const o = i * 6;
        const width = s.segs[o + 4] * S * swell * widen;
        // draw each segment at its own width by peeling off short strokes:
        // batching by width class keeps it to a handful of paths
        ctx.moveTo(X(s.segs[o]), Y(s.segs[o + 1]));
        ctx.lineTo(X(s.segs[o + 2]), Y(s.segs[o + 3]));
        started = true;
      }
      if (started) ctx.stroke();
    }
    // the channels again, now each at its own width, in three width classes
    for (let cls = 0; cls < 3; cls++) {
      const wMin = [0.007, 0.003, 0][cls], wMax = [1, 0.007, 0.003][cls];
      ctx.lineWidth = Math.max(0.6, [0.011, 0.005, 0.0022][cls] * S * swell);
      ctx.strokeStyle = `rgba(255,252,246,${[0.7, 0.55, 0.4][cls] * ink})`;
      ctx.beginPath();
      let any = false;
      for (let i = 0; i < shown; i++) {
        const o = i * 6;
        const ww = s.segs[o + 4];
        if (ww < wMin || ww >= wMax) continue;
        ctx.moveTo(X(s.segs[o]), Y(s.segs[o + 1]));
        ctx.lineTo(X(s.segs[o + 2]), Y(s.segs[o + 3]));
        any = true;
      }
      if (any) ctx.stroke();
    }

    // the growing tips glint with the highs: the work being done now
    if (c.high > 0.2 && shown > 0) {
      const tipsAt = Math.min(shown, s.segs.length / 6);
      ctx.fillStyle = `rgba(255,255,250,${0.5 * c.high * ink})`;
      ctx.beginPath();
      const rr = Math.max(0.8, S * 0.002);
      for (let i = Math.max(0, tipsAt - 40); i < tipsAt; i++) {
        const o = i * 6;
        ctx.moveTo(X(s.segs[o + 2]) + rr, Y(s.segs[o + 3]));
        ctx.arc(X(s.segs[o + 2]), Y(s.segs[o + 3]), rr, 0, TAU);
      }
      ctx.fill();
    }

    // the flood surge: a bright sheet at the mouth in the drop's first moments
    if (d.n > 0 && d.age < 0.5) {
      const k = 1 - d.age / 0.5;
      ctx.strokeStyle = `rgba(255,255,250,${0.5 * k})`;
      ctx.lineWidth = Math.max(1, S * 0.006 * k);
      ctx.beginPath();
      ctx.moveTo(w * 0.5 - w * 0.12 * (1 - k), h * 0.05);
      ctx.lineTo(w * 0.5 + w * 0.12 * (1 - k), h * 0.05);
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
