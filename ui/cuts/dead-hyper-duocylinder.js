// dead-hyper-duocylinder — the flat torus: the boundary of the duocylinder.
//
// The duocylinder is the four-dimensional product of two disks, and its surface
// is the Clifford torus — the flat torus, a genuine Euclidean square sewn shut,
// sitting in the 3-sphere with zero curvature. Drawn as its two families of
// circles (meridians and parallels of the square), the grid stays square as it
// turns, which a torus of revolution never does. The bass turns one family in
// its plane, the highs the other; near threads burn brighter than far ones, the
// beat brightens the surface, and a drop swells it through the pole.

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

const U = 26, V = 26, R2 = Math.sqrt(0.5);
const loops = [];
for (let j = 0; j < V; j++) {
  const vj = (j / V) * TAU;
  const loop = [];
  for (let i = 0; i <= U; i++) { const u = ((i % U) / U) * TAU; loop.push([Math.cos(u) * R2, Math.sin(u) * R2, Math.cos(vj) * R2, Math.sin(vj) * R2]); }
  loops.push(loop);
}
for (let i = 0; i < U; i++) {
  const ui = (i / U) * TAU;
  const loop = [];
  for (let j = 0; j <= V; j++) { const v = ((j % V) / V) * TAU; loop.push([Math.cos(ui) * R2, Math.sin(ui) * R2, Math.cos(v) * R2, Math.sin(v) * R2]); }
  loops.push(loop);
}

const BUCKETS = 6;
let last = -1, angA = 0, angB = 0;
const px = new Float32Array(128), py = new Float32Array(128), pz = new Float32Array(128);

export default {
  name: "dead-hyper-duocylinder",
  about: "the duocylinder's surface, the flat torus in the 3-sphere: a Euclidean square sewn shut, its two circle families turned by the bass and the highs",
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
      angA += dt * (0.38 + 1.1 * c.low + kick * 6);
      angB += dt * (0.3 + 1.2 * c.high + kick * 7);
    }
    last = t;

    const D = 2.2 - (d && d.age < 2 * beat ? 0.6 * Math.pow(1 - d.age / (2 * beat), 2) : 0);
    const tilt = 0.5 + 0.1 * c.mid;
    const g = 0.3 * t + 0.4 * c.mid; // a third, slow turn that tips the flat torus through itself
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
      const alpha = 0.06 + 0.42 * depth * depth + 0.08 * strike;
      ctx.strokeStyle = `rgba(255,250,242,${alpha})`;
      ctx.lineWidth = 0.55 + 0.75 * depth + 0.3 * strike;
      ctx.beginPath();
      for (let p = 0; p < seg.length; p += 4) { ctx.moveTo(cx + seg[p] * scale, cy - seg[p + 1] * scale); ctx.lineTo(cx + seg[p + 2] * scale, cy - seg[p + 3] * scale); }
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
