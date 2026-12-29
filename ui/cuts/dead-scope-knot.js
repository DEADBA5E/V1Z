// dead-scope-knot — a torus knot: a closed curve wound around a torus p times
// one way and q times the other, projected and turning in three dimensions.
//
// The knot is the (p,q)-torus knot, a real knot when p and q are coprime (the
// trefoil 2,3, the cinquefoil 2,5, and so on). The whole knot turns with the
// music's energy, the treble sharpens its line, and each drop steps to the
// next knot. Depth is drawn as brightness: the near side of the knot burns
// white, the far side sinks to nothing, so the scene shows through the back.

const TAU = Math.PI * 2;

const KNOTS = [[2, 3], [2, 5], [3, 4], [3, 5], [4, 5], [5, 7]];

function band(r, t, key) {
  const e = r.energy;
  const u = Math.max(0, Math.min(e[key].length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e[key].length - 1, i + 1), f = u - i;
  return e[key][i] + (e[key][j] - e[key][i]) * f;
}

function dropCount(r, t) {
  let n = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") n++; }
  return n;
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-scope-knot",
  about: "a torus knot — the trefoil, the cinquefoil and friends — turning in three dimensions with the music, its near side bright and its far side through to the scene",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const [p, q] = KNOTS[dropCount(r, t) % KNOTS.length];
    const R = 2, rr = 1;

    const low = band(r, t, "low"), mid = band(r, t, "mid"), high = band(r, t, "high");
    const full = (low + mid + high) / 3;

    const alpha = t * 0.24 + full * 0.7;         // the knot turns
    const beta = 0.62 + 0.16 * Math.sin(t * 0.13); // a gentle tumble
    const S = Math.min(w, h) * 0.21;

    const drop = lastDrop(r, t);
    const flare = drop ? Math.max(0, 1 - drop.age / (60 / r.bpm)) : 0;

    const N = 240;
    const L = 8;
    const buckets = Array.from({ length: L }, () => []);
    let px = 0, py = 0, pz = 0;

    for (let i = 0; i <= N; i++) {
      const ph = TAU * i / N;
      let x = (R + rr * Math.cos(q * ph)) * Math.cos(p * ph);
      let y = (R + rr * Math.cos(q * ph)) * Math.sin(p * ph);
      let z = rr * Math.sin(q * ph);
      const x1 = x * Math.cos(alpha) + z * Math.sin(alpha);
      const z1 = -x * Math.sin(alpha) + z * Math.cos(alpha);
      const y1 = y * Math.cos(beta) - z1 * Math.sin(beta);
      const z2 = y * Math.sin(beta) + z1 * Math.cos(beta);
      const f = 3.5 / (3.5 + z2);
      const X = cx + x1 * S * f, Y = cy + y1 * S * f;
      if (i) {
        const zz = (pz + z2) / 2;
        const l = Math.max(0, Math.min(L - 1, Math.floor(((zz + 1) / 2) * L)));
        buckets[l].push(px, py, X, Y);
      }
      px = X; py = Y; pz = z2;
    }

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    for (let l = 0; l < L; l++) {
      const seg = buckets[l];
      if (!seg.length) continue;
      const depth = (l + 0.5) / L;                 // 0 far, 1 near
      ctx.beginPath();
      for (let i = 0; i < seg.length; i += 4) {
        ctx.moveTo(seg[i], seg[i + 1]);
        ctx.lineTo(seg[i + 2], seg[i + 3]);
      }
      ctx.strokeStyle = `rgba(255,252,246,${((0.06 + 0.6 * depth * depth) * (0.5 + 0.5 * full) + 0.3 * flare * depth).toFixed(3)})`;
      ctx.lineWidth = Math.max(0.7, 1.1 + 1.8 * high * depth);
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
