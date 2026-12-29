// dead-lsys-tree — Lindenmayer's own tree, grown iteration by iteration.
//
// The bracketed L-system from The Algorithmic Beauty of Plants: axiom F, one
// rule F -> FF+[+F-F-F]-[-F+F+F], a turn of about 23 degrees. The turtle reads
// the string: F draws a length, + and - turn, [ and ] are push and pop — the
// branches. One rewriting of the whole string is one season of growth: the
// cut grows the tree through its first four iterations, each a bigger and
// bushier tree, then a drop fells it and a sapling rises again. The wind is
// real bending: a turn's angle is perturbed by a sway that grows with depth,
// so the trunk barely moves and every twig worries in it; each kick is a gust
// on a damped spring. The lows thicken the trunk, the highs light the leaf
// tips. Light on nothing: only the branches are drawn.

const RULE = "FF+[+F-F-F]-[-F+F+F]";
const ITERS = 4;
const SEASON = 2.6;          // seconds per iteration of growth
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

// the last drop at or before t; the track's start is the first planting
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

// per drop: the rewritten strings, each turn's jitter and sway phase, and the
// grown tree's bounding box (so every season is scaled to fit the frame)
let cache = { drop: -1, iters: null, tops: null };

// a walk with no wind, for measuring how tall a season's tree stands
function measure(syms, delta, L) {
  let x = 0, y = 0, th = -Math.PI / 2, depth = 0, top = 0;
  const stack = [];
  for (const s of syms) {
    if (s.c === 0) { y += Math.sin(th) * L; x += Math.cos(th) * L; if (-y > top) top = -y; }
    else if (s.c === 1) th += delta + s.j;
    else if (s.c === 2) th -= delta + s.j;
    else if (s.c === 3) { stack.push(x, y, th, depth); depth++; }
    else { depth = stack.pop(); th = stack.pop(); y = stack.pop(); x = stack.pop(); }
  }
  return top;
}

function grown(drop) {
  if (cache.drop === drop.n) return cache;
  const rnd = prng(0x1ce5 ^ (drop.n * 31337));
  const delta = (20 + 6 * rnd()) * Math.PI / 180;   // this tree's own branching angle
  const iters = [];
  const tops = [];
  let str = "F";
  for (let g = 1; g <= ITERS; g++) {
    str = str.replace(/F/g, RULE);
    // walk the string once, recording per-symbol data the frame walk needs
    const syms = [];
    let depth = 0;
    for (const ch of str) {
      if (ch === "F") syms.push({ c: 0, d: depth, j: 0, p: 0, term: false });
      else if (ch === "+") syms.push({ c: 1, d: depth, j: (rnd() - 0.5) * 0.09, p: rnd() * TAU });
      else if (ch === "-") syms.push({ c: 2, d: depth, j: (rnd() - 0.5) * 0.09, p: rnd() * TAU });
      else if (ch === "[") { depth++; syms.push({ c: 3 }); }
      else { depth--; syms.push({ c: 4 }); }
    }
    iters.push({ syms, delta });
    tops.push(measure(syms, delta, 1));
  }
  cache = { drop: drop.n, iters, tops };
  return cache;
}

// gusts: each kick rocks the crown on a damped spring
function gust(r, c, t) {
  let impulse = 0;
  for (let b = Math.max(0, c.beat - 5); b <= c.beat; b++) {
    const dt = t - r.beats[b];
    if (dt < 0 || dt > 2.5) continue;
    impulse += Math.sin(dt * 8.5) * Math.exp(-dt / 1.1);
  }
  return impulse * (0.3 + 0.7 * c.low);
}

export default {
  name: "dead-lsys-tree",
  about: "Lindenmayer's bracketed L-system tree, one rewriting a season; the kicks gust through it (the trunk barely moves, the twigs worry), a drop fells it and a sapling rises",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const tree = grown(d);

    ctx.clearRect(0, 0, w, h);

    const g = Math.min(ITERS, 1 + Math.floor(d.age / SEASON));
    const { syms, delta } = tree.iters[g - 1];
    // the newest season's shoots lengthen in their first moments
    const growF = 0.3 + 0.7 * Math.min(1, (d.age - (g - 1) * SEASON) / 0.7);

    // walk the string with the wind in it: a turn perturbs everything after it
    // in its subtree, which is how a tree actually sways. The tree's own
    // height is measured at build time, so every season fits the frame.
    const L = (h * 0.8 / tree.tops[g - 1]) * growF * Math.pow(0.62, ITERS - g);
    const windBase = (0.012 + 0.035 * c.mid) + 0.05 * Math.abs(gust(r, c, t));
    const windT = 1.35 * t + 2.0 * gust(r, c, t) * 0.2;
    const ink = 0.5 + 0.5 * c.full;

    let x = w / 2, y = h * 0.98, th = -Math.PI / 2, depth = 0, maxD = 1;
    const stack = [];
    // three width classes: trunk, bough, twig
    const paths = [[], [], []];
    const tips = [];
    for (const s of syms) {
      if (s.c === 0) {
        const nx = x + Math.cos(th) * L, ny = y + Math.sin(th) * L;
        const cls = depth <= 1 ? 0 : depth === 2 ? 1 : 2;
        paths[cls].push(x, y, nx, ny);
        if (depth >= 3) tips.push(nx, ny);
        x = nx; y = ny;
      } else if (s.c === 1 || s.c === 2) {
        const sign = s.c === 1 ? 1 : -1;
        th += sign * (delta + s.j + windBase * Math.min(depth, 5) * Math.sin(windT + s.p));
      } else if (s.c === 3) {
        stack.push(x, y, th, depth); depth++;
        if (depth > maxD) maxD = depth;
      } else {
        depth = stack.pop(); th = stack.pop(); y = stack.pop(); x = stack.pop();
      }
    }

    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";
    const widths = [h * 0.0075 * (0.7 + 0.6 * c.low), h * 0.0035, h * 0.0018];
    const alphas = [0.85, 0.7, 0.55];
    for (let k = 0; k < 3; k++) {
      const p = paths[k];
      if (!p.length) continue;
      ctx.lineWidth = Math.max(0.6, widths[k]);
      ctx.strokeStyle = `rgba(255,252,244,${alphas[k] * ink})`;
      ctx.beginPath();
      for (let i = 0; i < p.length; i += 4) { ctx.moveTo(p[i], p[i + 1]); ctx.lineTo(p[i + 2], p[i + 3]); }
      ctx.stroke();
    }
    // the leaf tips catch the highs
    if (tips.length && c.high > 0.15) {
      ctx.fillStyle = `rgba(255,255,250,${0.5 * c.high * ink})`;
      const rr = Math.max(0.8, h * 0.0022);
      ctx.beginPath();
      for (let i = 0; i < tips.length; i += 2) { ctx.moveTo(tips[i] + rr, tips[i + 1]); ctx.arc(tips[i], tips[i + 1], rr, 0, TAU); }
      ctx.fill();
    }
    // the felling shock: a ring at the ground in the first half second
    if (d.n > 0 && d.age < 0.6) {
      const k = d.age / 0.6;
      ctx.strokeStyle = `rgba(255,255,250,${0.5 * (1 - k)})`;
      ctx.lineWidth = 1.5;
      ctx.beginPath(); ctx.arc(w / 2, h * 0.98, k * w * 0.3, Math.PI, TAU); ctx.stroke();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};