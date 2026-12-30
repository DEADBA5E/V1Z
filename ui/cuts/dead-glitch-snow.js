// dead-glitch-snow — a screen of analog static, sparse so the scene shows through.
//
// A field of white specks, pre-rendered once and shifted a hair each frame so
// the snow dances without a brightness flicker. The highs thicken it; every beat
// a fresh flurry of specks lights, and a drop whips the snow into a dense squall
// that settles as the band does. Light on nothing.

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

let tile = null, tileW = 0, tileH = 0;
function speckCanvas(w, h) {
  if (tile && tileW === w && tileH === h) return tile;
  const c = document.createElement("canvas");
  c.width = w; c.height = h;
  const g = c.getContext("2d");
  // ~4% of pixels lit, specks of 1-3 px at varying dimness
  const n = Math.floor(w * h * 0.04);
  for (let k = 0; k < n; k++) {
    const x = hash(k * 3 + 1) * w, y = hash(k * 3 + 2) * h;
    const a = 0.25 + 0.55 * hash(k * 3 + 3);
    const s = 1 + Math.floor(hash(k * 3 + 4) * 2.4);
    g.fillStyle = `rgba(255,252,246,${a.toFixed(3)})`;
    g.fillRect(x, y, s, s);
  }
  tile = c; tileW = w; tileH = h;
  return tile;
}

export default {
  name: "dead-glitch-snow",
  about: "analog static as a sparse field of specks: it dances, the highs thicken it, every beat a flurry, a drop a dense squall that settles",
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

    const speck = speckCanvas(w, h);
    // the snow dances: two fields, offset a hair each frame, never a bright flash
    const jx = Math.floor(hash(Math.floor(t * 24) * 7 + 1) * 3) - 1;
    const jy = Math.floor(hash(Math.floor(t * 24) * 7 + 2) * 3) - 1;

    const base = 0.30 + 0.55 * c.high;
    let dropBoost = 0;
    if (d && d.age < beat * 2) dropBoost = (1 - d.age / (beat * 2));
    const beatBoost = 0.5 * strike;

    const level = Math.min(0.9, base + dropBoost + beatBoost);
    ctx.globalAlpha = level;
    ctx.drawImage(speck, jx, jy);
    if (level > 0.55) ctx.drawImage(speck, jx + 3, jy - 2);
    ctx.globalAlpha = 1;

    ctx.globalCompositeOperation = "source-over";
  },
};
