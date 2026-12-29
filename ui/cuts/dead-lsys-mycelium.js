// dead-lsys-mycelium — a mycelium colonising its substrate.
//
// A fungal spore puts out a thread, and the thread's tip grows by extension,
// steering toward the food it senses and branching as it goes, until the
// threads have woven a dense web across the forest floor. The rule here is
// space colonisation (Runions, Fuhrer, Lane, Federl, Rolland-Lagan & Prusinkiewicz,
// 2007): scattered nutrient points pull the nearest growing tip toward them,
// a tip lengthens one step along the average of those pulls, and the points it
// reaches are consumed — so the colony branches where food lies in two
// directions and thins where it is all gone, exactly as a mycelium explores.
// The bass is the feed: it fattens the threads and drives the front. The
// highs light the newest tips, the work being done now. A drop is a new
// spore: the old web dissolves and a fresh colony radiates from the centre.
// Light on nothing: only the hyphae are drawn.

const ATTRACT = 520;      // nutrient points on the substrate
const NODES_MAX = 3200;   // hyphal nodes in a full colony
const DRY = 15;           // seconds from spore to full web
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

// the last drop at or before t; the track's start is the first spore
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

// --- the colony, simulated once per spore and cached ---
// Substrate is unit height by A wide; the spore sits at the centre.

let sim = { drop: -1, A: -1, segs: null, nxs: null, nys: null };

function grow(drop, A) {
  if (sim.drop === drop.n && sim.A === A) return sim;
  const rnd = prng((0x9eC << 5) ^ (drop.n * 74707 + 0x6d2));
  const cx = A / 2, cy = 0.5;
  const rx = 0.46 * A, ry = 0.46;

  // nutrient points, uniform inside an ellipse about the spore
  const att = new Float32Array(ATTRACT * 2);
  const alive = new Uint8Array(ATTRACT);
  let n0 = 0;
  while (n0 < ATTRACT) {
    const x = cx + (rnd() * 2 - 1) * rx, y = cy + (rnd() * 2 - 1) * ry;
    const e = ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2;
    if (e > 1) continue;
    att[2 * n0] = x; att[2 * n0 + 1] = y; alive[n0] = 1; n0++;
  }
  let aliveCount = ATTRACT;

  const nxs = [cx], nys = [cy];
  const segs = [];

  const CELL = 0.07, K = 4096;
  const nodeHash = new Map();
  const key = (x, y) => Math.floor(x / CELL) * K + Math.floor(y / CELL);
  const addNode = (x, y) => {
    const idx = nxs.length;
    nxs.push(x); nys.push(y);
    const k = key(x, y);
    let a = nodeHash.get(k); if (!a) nodeHash.set(k, a = []); a.push(idx);
    return idx;
  };
  addNode(cx, cy);

  const R = 0.1, Dk = 0.011, DL = 0.015;
  let guard = 0, starved = 0;
  while (aliveCount > 0 && nxs.length < NODES_MAX && guard++ < 60000) {
    // associate each food point with the nearest tip within reach
    const assoc = new Map();
    const c = Math.ceil(R / CELL);
    for (let a = 0; a < ATTRACT; a++) {
      if (!alive[a]) continue;
      const ax = att[2 * a], ay = att[2 * a + 1];
      const gx = Math.floor(ax / CELL), gy = Math.floor(ay / CELL);
      let best = -1, bestD = R * R;
      for (let dy = -c; dy <= c; dy++) for (let dx = -c; dx <= c; dx++) {
        const list = nodeHash.get((gx + dx) * K + (gy + dy));
        if (!list) continue;
        for (const ni of list) {
          const ddx = nxs[ni] - ax, ddy = nys[ni] - ay, d2 = ddx * ddx + ddy * ddy;
          if (d2 < bestD) { bestD = d2; best = ni; }
        }
      }
      if (best >= 0) {
        let e = assoc.get(best);
        if (!e) assoc.set(best, e = [0, 0, 0]);
        e[0] += ax; e[1] += ay; e[2]++;
      }
    }
    if (!assoc.size) break;
    let grew = 0;
    const before = aliveCount;
    for (const [ni, e] of assoc) {
      const mx = e[0] / e[2], my = e[1] / e[2];
      let dx = mx - nxs[ni], dy = my - nys[ni];
      const d = Math.hypot(dx, dy);
      if (d < 1e-6) continue;
      dx /= d; dy /= d;
      const nx = nxs[ni] + dx * DL, ny = nys[ni] + dy * DL;
      addNode(nx, ny);
      segs.push(nxs[ni], nys[ni], nx, ny);
      // consume the food the new tip has reached
      for (let a = 0; a < ATTRACT; a++) {
        if (!alive[a]) continue;
        const ddx = att[2 * a] - nx, ddy = att[2 * a + 1] - ny;
        if (ddx * ddx + ddy * ddy < Dk * Dk) { alive[a] = 0; aliveCount--; }
      }
      grew++;
    }
    if (!grew) break;
    // a few crumbs always sit in the gaps between threads and can never be
    // reached; when several rounds eat nothing, the colony has finished and
    // every tip would otherwise converge on the crumbs and collapse to a dot.
    if (aliveCount === before) { if (++starved >= 4) break; } else starved = 0;
  }

  sim = { drop: drop.n, A, segs: new Float32Array(segs), nxs, nys };
  return sim;
}

export default {
  name: "dead-lsys-mycelium",
  about: "a mycelium colonising its substrate by space colonisation: food points pull the nearest tips, which branch where the food splits and thin where it is gone; the bass feeds it, the highs light the new tips, a drop sows a fresh colony",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const A = w / h;
    const s = grow(d, A);

    ctx.clearRect(0, 0, w, h);

    const total = s.segs.length / 4;
    const frac = Math.min(1, d.age / DRY);
    const shown = Math.floor(total * frac);
    const ink = 0.5 + 0.5 * c.full;

    const X = (u) => u * h, Y = (v) => v * h;

    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    // the web in three age bands: the oldest dim, the newest (the front) bright
    const front = shown - Math.min(shown * 0.12, 260);
    for (let band = 0; band < 3; band++) {
      const a = [0.42, 0.6, 0.82][band] * ink;
      ctx.strokeStyle = `rgba(255,251,244,${a})`;
      ctx.lineWidth = Math.max(0.8, h * (0.0042 + 0.0020 * c.low) * [0.8, 1.15, 1.5][band]);
      ctx.beginPath();
      let any = false;
      for (let i = 0; i < shown; i++) {
        const want = i >= front ? 2 : (i / total < 0.4 ? 0 : 1);
        if (want !== band) continue;
        const o = i * 4;
        ctx.moveTo(X(s.segs[o]), Y(s.segs[o + 1]));
        ctx.lineTo(X(s.segs[o + 2]), Y(s.segs[o + 3]));
        any = true;
      }
      if (any) ctx.stroke();
    }

    // the newest tips, lit by the highs: the colony's growing front
    if (c.high > 0.1) {
      ctx.fillStyle = `rgba(255,255,250,${0.5 * c.high * ink})`;
      ctx.beginPath();
      const rr = Math.max(0.7, h * 0.005 * (0.5 + 0.6 * c.high));
      for (let k = Math.max(0, shown - 120); k < shown; k++) {
        const o = k * 4;
        ctx.moveTo(X(s.segs[o + 2]) + rr, Y(s.segs[o + 3]));
        ctx.arc(X(s.segs[o + 2]), Y(s.segs[o + 3]), rr, 0, TAU);
      }
      ctx.fill();
    }

    // the spore: a faint breathing node at the centre of it all
    const sx = X(A / 2), sy = Y(0.5);
    ctx.fillStyle = `rgba(255,253,248,${0.22 + 0.2 * c.full})`;
    ctx.beginPath();
    ctx.arc(sx, sy, Math.max(1, h * 0.006), 0, TAU);
    ctx.fill();

    // a drop sows a new spore: a brief bright ring as the old web lets go
    if (d.n > 0 && d.age < 0.8) {
      const k = Math.max(0, 1 - d.age / 0.8);
      ctx.strokeStyle = `rgba(255,255,252,${0.5 * k})`;
      ctx.lineWidth = Math.max(1, h * 0.006 * k);
      ctx.beginPath();
      ctx.arc(sx, sy, h * (0.3 * (1 - k) + 0.06), 0, TAU);
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
