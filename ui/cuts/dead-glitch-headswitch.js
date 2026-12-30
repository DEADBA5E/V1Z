// dead-glitch-headswitch — a VHS deck's head-switching noise and dropouts.
//
// At the very bottom of the frame, where the video head hands off every field,
// a band of noise shimmers; above it, dropout streaks — short horizontal white
// comets — fire across the picture. The bass fattens the band, every beat fires
// a few dropouts, and a drop fills the frame with them for a moment before they
// settle. Light on nothing.

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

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
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const BANDH = 96;
let band = null, bandW = 0;
function noiseBand(w) {
  if (band && bandW === w) return band;
  const c = document.createElement("canvas");
  c.width = w; c.height = BANDH;
  const g = c.getContext("2d");
  const n = Math.floor(w * BANDH * 0.08);
  for (let k = 0; k < n; k++) {
    const x = hash(k * 5 + 1) * w, y = hash(k * 5 + 2) * BANDH;
    const a = 0.2 + 0.6 * hash(k * 5 + 3);
    g.fillStyle = `rgba(255,252,246,${a.toFixed(3)})`;
    g.fillRect(x, y, 2 + hash(k * 5 + 4) * 4, 1);
  }
  band = c; bandW = w;
  return band;
}

export default {
  name: "dead-glitch-headswitch",
  about: "a VHS deck's head-switch: a noise band at the bottom of the frame and white dropout streaks over it, the bass fattening the band, a drop filling the frame with them",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 3);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the head-switch band, its height and brightness riding the bass
    const bh = Math.min(BANDH, Math.floor(h * (0.07 + 0.06 * c.low + 0.07 * strike)));
    const nb = noiseBand(w);
    const jx = Math.floor(hash(Math.floor(t * 20) * 3 + 1) * 4) - 2;
    ctx.globalAlpha = 0.62 + 0.32 * c.low;
    ctx.drawImage(nb, 0, BANDH - bh, w, bh, jx, h - bh, w, bh);
    ctx.globalAlpha = 1;

    // dropouts: short white comets, a few per beat, a burst on a drop
    let count = strike > 0.05 ? Math.floor(2 + 3 * strike) : 0;
    let dropK = 0;
    if (d && d.age < beat * 1.5) { dropK = 1 - d.age / (beat * 1.5); count += Math.floor(10 * dropK); }
    ctx.strokeStyle = "rgba(255,255,250,0.5)";
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    for (let s = 0; s < count; s++) {
      const y = h * (0.06 + 0.82 * hash(s * 13 + c.beat * 7 + 1));
      const x0 = w * hash(s * 17 + c.beat * 7 + 2);
      const len = w * (0.06 + 0.30 * hash(s * 19 + c.beat * 7 + 3)) * (1 + dropK);
      ctx.moveTo(x0, y);
      ctx.lineTo(x0 + len, y);
    }
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
