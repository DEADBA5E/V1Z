// dead-hyper-hopftori — the Hopf fibration whole: the 3-sphere as nested tori.
//
// Each latitude of the base sphere pulls back to a flat torus in the 3-sphere,
// and those tori nest one inside the next, shrinking to a single circle at each
// pole; between them the whole 3-sphere is filled with circles, any two linked
// once. Drawn here are several of those tori, each traced by its own circles.
// The bass turns one plane and the highs the other, and a slow third turn tips
// the stack so the tori pass through each other and the pole. The beat
// brightens the stack; a drop swells it through the pole.

const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz;
  const at = (tt) => { const u = Math.max(0, Math.min(e.full.length - 1, tt * hz)); const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i; return (arr) => arr[i] + (arr[j] - arr[i]) * f; };
  return { beat: b, phase, bar, low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// a few latitudes of the base sphere: rho = |z1/z0|, geometric from 0.12 to 8
const RHOS = [0.12, 0.34, 0.72, 1.4, 3.0, 8.0];
const A = 10, B = 10, SEG = 18;
const loops = [];
for (const rho of RHOS) {
  const nrm = 1 / Math.sqrt(1 + rho * rho);
  // the circles in the first plane (the fibres, fixing the second angle)
  for (let j = 0; j < B; j++) {
    const ps = (j / B) * TAU;
    const loop = [];
    for (let s = 0; s <= SEG; s++) { const ph = (s / SEG) * TAU; loop.push([Math.cos(ph) * nrm, Math.sin(ph) * nrm, rho * Math.cos(ps) * nrm, rho * Math.sin(ps) * nrm]); }
    loops.push(loop);
  }
  // the circles in the second plane (fixing the first angle)
  for (let i = 0; i < A; i++) {
    const ph = (i / A) * TAU;
    const loop = [];
    for (let s = 0; s <= SEG; s++) { const ps = (s / SEG) * TAU; loop.push([Math.cos(ph) * nrm, Math.sin(ph) * nrm, rho * Math.cos(ps) * nrm, rho * Math.sin(ps) * nrm]); }
    loops.push(loop);
  }
}

const BUCKETS = 6;
let last = -1, angA = 0, angB = 0;
const px = new Float32Array(128), py = new Float32Array(128), pz = new Float32Array(128);

export default {
  name: "dead-hyper-hopftori",
  about: "the Hopf fibration whole: the 3-sphere as nested flat tori, one per latitude of the base sphere, filling the space with circles any two of which link once",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);
    const strike = Math.pow(1 - c.phase, 2);

    if (last < 0 || t < last || t - last > 2) { angA = angB = 0; }
    else {
      const dt = t - last;
      let kick = 0;
      if (d && d.age < 2 * beat) kick = Math.pow(1 - d.age / (2 * beat), 2);
      angA += dt * (0.34 + 1.0 * c.low + kick * 6);
      angB += dt * (0.28 + 1.1 * c.high + kick * 7);
    }
    last = t;

    const D = 2.2 - (d && d.age < 2 * beat ? 0.6 * Math.pow(1 - d.age / (2 * beat), 2) : 0);
    const tilt = 0.5 + 0.1 * c.mid;
    const g = 0.28 * t + 0.4 * c.mid;
    const ca = Math.cos(angA), sa = Math.sin(angA), cb = Math.cos(angB), sb = Math.sin(angB);
    const cg = Math.cos(g), sg = Math.sin(g);
    const ct = Math.cos(tilt), st = Math.sin(tilt);
    const scale = Math.min(w, h) * 0.38;
    const cx = w / 2, cy = h / 2;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    const paths = Array.from({ length: BUCKETS }, () => []);

    for (const loop of loops) {
      const n = loop.length;
      let zmin = Infinity, zmax = -Infinity;
      for (let i = 0; i < n; i++) {
        const v = loop[i];
        const x = v[0] * ca - v[1] * sa, y = v[0] * sa + v[1] * ca;
        const z = v[2] * cb - v[3] * sb, ww = v[2] * sb + v[3] * cb;
        const x2 = x * cg - z * sg, z2 = x * sg + z * cg;
        const s = D / (D - ww);
        const X = x2 * s, Y = y * s, Z = z2 * s;
        px[i] = X; py[i] = Y * ct - Z * st; pz[i] = Y * st + Z * ct;
        if (pz[i] < zmin) zmin = pz[i];
        if (pz[i] > zmax) zmax = pz[i];
      }
      const span = (zmax - zmin) || 1;
      for (let i = 0; i < n - 1; i++) {
        const dmid = (pz[i] + pz[i + 1]) / 2;
        let k = Math.floor((dmid - zmin) / span * BUCKETS);
        if (k < 0) k = 0; else if (k >= BUCKETS) k = BUCKETS - 1;
        paths[k].push(px[i], py[i], px[i + 1], py[i + 1]);
      }
    }

    for (let k = 0; k < BUCKETS; k++) {
      const seg = paths[k];
      if (!seg.length) continue;
      const depth = (k + 0.5) / BUCKETS;
      const alpha = 0.06 + 0.4 * depth * depth + 0.08 * strike;
      ctx.strokeStyle = `rgba(255,250,242,${alpha})`;
      ctx.lineWidth = 0.55 + 0.7 * depth + 0.3 * strike;
      ctx.beginPath();
      for (let p = 0; p < seg.length; p += 4) { ctx.moveTo(cx + seg[p] * scale, cy - seg[p + 1] * scale); ctx.lineTo(cx + seg[p + 2] * scale, cy - seg[p + 3] * scale); }
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
