// dead-scope-rose — a rose curve: r = cos(k·θ) in polar form, the flower a
// scope draws when one sine drives the radius and its angle turns.
//
// k is a rational p/q, so the rose closes after q turns with p petals (or 2p
// when p and q are both odd): five, six, seven petals and up. The full band
// breathes the flower's size, the treble sharpens its line, the whole rose
// turns slowly, and each drop steps k to the next rose in the set.

const TAU = Math.PI * 2;

// coprime p/q with pleasing petal counts (5, 6, 7, 8, 10, 14)
const ROSES = [[5, 3], [3, 2], [7, 3], [4, 3], [5, 2], [7, 4]];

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
  name: "dead-scope-rose",
  about: "a rose curve r = cos(k·θ): a petalled flower the scope draws, its size the full band, its line the treble, each drop a new k",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const [p, q] = ROSES[dropCount(r, t) % ROSES.length];
    const k = p / q;

    const low = band(r, t, "low"), mid = band(r, t, "mid"), high = band(r, t, "high");
    const full = (low + mid + high) / 3;

    const turn = t * 0.07 + mid * 0.4;
    const amp = Math.min(w, h) * 0.4 * (0.55 + 0.45 * full);
    const drop = lastDrop(r, t);
    const flare = drop ? Math.max(0, 1 - drop.age / (60 / r.bpm)) : 0;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const N = 140 * q;
    ctx.beginPath();
    for (let i = 0; i <= N; i++) {
      const th = (TAU * q * i) / N;
      const rad = Math.cos(k * th) * amp;
      const x = cx + rad * Math.cos(th + turn);
      const y = cy + rad * Math.sin(th + turn);
      i ? ctx.lineTo(x, y) : ctx.moveTo(x, y);
    }
    ctx.strokeStyle = `rgba(255,252,246,${0.5 + 0.35 * full + 0.35 * flare})`;
    ctx.lineWidth = Math.max(0.7, 1.1 + 2.0 * high);
    ctx.stroke();

    // the petal tips glow a touch brighter
    ctx.strokeStyle = `rgba(255,255,253,${0.25 + 0.4 * flare})`;
    ctx.lineWidth = Math.max(0.6, 0.8 + 1.2 * high);
    ctx.beginPath();
    let first = true;
    for (let i = 0; i <= N; i++) {
      const th = (TAU * q * i) / N;
      const rad = Math.cos(k * th) * amp;
      if (Math.abs(rad) < amp * 0.05) continue;
      const x = cx + rad * Math.cos(th + turn);
      const y = cy + rad * Math.sin(th + turn);
      first ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
      first = false;
    }
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
