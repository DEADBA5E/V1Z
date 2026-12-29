// dead-hyper-hopflink — the Hopf fibration's circles: a chain of linked rings.
//
// The 3-sphere is a bundle of circles over the 2-sphere: through each point
// passes one great circle, its fibre, and any two fibres link exactly once.
// Drawn here is a chain of the fibres over the equator, plus the two poles'
// fibres, in double rotation: the bass turns one plane and the highs the other,
// so the rings drift out of round and link and relink. A circle passing the
// pole of projection stretches into a line and comes back — a great circle is a
// circle or a line, by where you look. The beat brightens the chain; a drop
// spins it through the pole.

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

// the fibres: N over the equator of the base sphere, plus the two poles
const N = 10, SEG = 80, R2 = Math.sqrt(0.5);
const loops = [];
for (let k = 0; k < N; k++) {
  const th = (k / N) * TAU;
  const loop = [];
  for (let s = 0; s <= SEG; s++) {
    const ph = (s / SEG) * TAU;
    loop.push([Math.cos(ph) * R2, Math.sin(ph) * R2, Math.cos(ph + th) * R2, Math.sin(ph + th) * R2]);
  }
  loops.push(loop);
}
loops.push((function () { const loop = []; for (let s = 0; s <= SEG; s++) { const ph = (s / SEG) * TAU; loop.push([Math.cos(ph), Math.sin(ph), 0, 0]); } return loop; })());
loops.push((function () { const loop = []; for (let s = 0; s <= SEG; s++) { const ph = (s / SEG) * TAU; loop.push([0, 0, Math.cos(ph), Math.sin(ph)]); } return loop; })());

const BUCKETS = 6;
let last = -1, angA = 0, angB = 0;
const px = new Float32Array(128), py = new Float32Array(128), pz = new Float32Array(128);

export default {
  name: "dead-hyper-hopflink",
  about: "the Hopf fibration's circles: a chain of great circles of the 3-sphere, any two linked once, turned by the bass and the highs so each ring drifts out of round and back",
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
      angA += dt * (0.42 + 1.15 * c.low + kick * 7);
      angB += dt * (0.34 + 1.25 * c.high + kick * 8);
    }
    last = t;

    const D = 2.0 - (d && d.age < 2 * beat ? 0.65 * Math.pow(1 - d.age / (2 * beat), 2) : 0);
    const tilt = 0.5 + 0.1 * c.mid;
    const ca = Math.cos(angA), sa = Math.sin(angA), cb = Math.cos(angB), sb = Math.sin(angB);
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
        const s = D / (D - ww);
        const X = x * s, Y = y * s, Z = z * s;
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
      const alpha = 0.09 + 0.5 * depth * depth + 0.1 * strike;
      ctx.strokeStyle = `rgba(255,250,242,${alpha})`;
      ctx.lineWidth = 0.7 + 1.1 * depth + 0.4 * strike;
      ctx.beginPath();
      for (let p = 0; p < seg.length; p += 4) { ctx.moveTo(cx + seg[p] * scale, cy - seg[p + 1] * scale); ctx.lineTo(cx + seg[p + 2] * scale, cy - seg[p + 3] * scale); }
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
