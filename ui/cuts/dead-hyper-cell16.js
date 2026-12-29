// dead-hyper-cell16 — the 16-cell, the four-dimensional cross polytope.
//
// Eight corners: the four axes' ends, ±e₀…±e₃. Every corner joins every other
// except its own opposite, twenty-four edges through one point short of the
// complete graph. It is the tesseract's dual — the cube's vertices become the
// 16-cell's cells and back — and in double rotation it opens like a star the
// bass and the highs turn in two planes at once. Drawn with its eight corners
// lit, the near ones big and bright, the far ones faint; the beat swells them,
// a drop spins the figure through the pole of projection.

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

const V = [];
for (let i = 0; i < 8; i++) { const v = [0, 0, 0, 0]; v[i >> 1] = (i & 1) ? 1 : -1; V.push(v); }
const E = [];
for (let i = 0; i < 8; i++) for (let j = i + 1; j < 8; j++) if (j !== (i ^ 1)) E.push([i, j]);

const BUCKETS = 5;
let last = -1, angA = 0, angB = 0;
const sx = new Float32Array(V.length), sy = new Float32Array(V.length), dz = new Float32Array(V.length);

export default {
  name: "dead-hyper-cell16",
  about: "the 16-cell, the cross polytope in four dimensions: eight corners all joined but to their opposites, turned in two planes by the bass and the highs, its corners lit like a star",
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
      angA += dt * (0.4 + 1.1 * c.low + kick * 6);
      angB += dt * (0.3 + 1.2 * c.high + kick * 8);
    }
    last = t;

    const D = 2.3 - (d && d.age < 2 * beat ? 0.6 * Math.pow(1 - d.age / (2 * beat), 2) : 0);
    const tilt = 0.5 + 0.1 * c.mid;
    const ca = Math.cos(angA), sa = Math.sin(angA), cb = Math.cos(angB), sb = Math.sin(angB);
    const ct = Math.cos(tilt), st = Math.sin(tilt);
    const scale = Math.min(w, h) * 0.40;
    const cx = w / 2, cy = h / 2;

    let zmin = Infinity, zmax = -Infinity;
    for (let i = 0; i < V.length; i++) {
      const v = V[i];
      const x = v[0] * ca - v[1] * sa, y = v[0] * sa + v[1] * ca;
      const z = v[2] * cb - v[3] * sb, ww = v[2] * sb + v[3] * cb;
      const s = D / (D - ww);
      const X = x * s, Y = y * s, Z = z * s;
      const Y2 = Y * ct - Z * st, Z2 = Y * st + Z * ct;
      sx[i] = X; sy[i] = Y2; dz[i] = Z2;
      if (Z2 < zmin) zmin = Z2;
      if (Z2 > zmax) zmax = Z2;
    }
    const span = (zmax - zmin) || 1;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    const paths = Array.from({ length: BUCKETS }, () => []);
    for (const [a, b] of E) {
      const dmid = (dz[a] + dz[b]) / 2;
      let k = Math.floor((dmid - zmin) / span * BUCKETS);
      if (k < 0) k = 0; else if (k >= BUCKETS) k = BUCKETS - 1;
      paths[k].push(sx[a], sy[a], sx[b], sy[b]);
    }
    for (let k = 0; k < BUCKETS; k++) {
      const seg = paths[k];
      if (!seg.length) continue;
      const depth = (k + 0.5) / BUCKETS;
      const alpha = 0.08 + 0.5 * depth * depth + 0.1 * strike;
      ctx.strokeStyle = `rgba(255,250,242,${alpha})`;
      ctx.lineWidth = 0.7 + 1.2 * depth + 0.4 * strike;
      ctx.beginPath();
      for (let p = 0; p < seg.length; p += 4) { ctx.moveTo(cx + seg[p] * scale, cy - seg[p + 1] * scale); ctx.lineTo(cx + seg[p + 2] * scale, cy - seg[p + 3] * scale); }
      ctx.stroke();
    }

    for (let i = 0; i < V.length; i++) {
      const depth = (dz[i] - zmin) / span;
      const alpha = 0.35 + 0.55 * depth + 0.3 * strike;
      const rr = 1.6 + 2.6 * depth + 2.0 * strike;
      ctx.fillStyle = `rgba(255,252,248,${Math.min(1, alpha)})`;
      ctx.beginPath();
      ctx.arc(cx + sx[i] * scale, cy - sy[i] * scale, rr, 0, TAU);
      ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
