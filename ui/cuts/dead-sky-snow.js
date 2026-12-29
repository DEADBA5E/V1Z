// dead-sky-snow — snow that falls through a moving wind field. Each flake drifts
// with a coherent low-frequency wind (not an independent dot), so whole banks
// of snow shear and curl together; near flakes are larger and fall faster, far
// flakes small and slow. The beat is a gust that pushes the field, the highs
// are the flakes' twinkle, the lows set how fast it all comes down.

const TAU = Math.PI * 2;
const N = 220;

let seed = 0x9e3779b9;
function rand() {
  seed ^= seed << 13; seed >>>= 0; seed ^= seed >>> 17; seed ^= seed << 5; seed >>>= 0;
  return seed / 4294967296;
}
function rng(n) { seed = (0x9e3779b9 ^ (n * 2654435761)) >>> 0; }

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz;
  const at = (tt) => { const u = Math.max(0, Math.min(e.full.length - 1, tt * hz)); const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i; return (a) => a[i] + (a[j] - a[i]) * f; };
  return { beat: b, phase, bar, low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

let flakes = null, last = -1;

function reset(w, h) {
  rng(0x534e4f57);
  flakes = [];
  for (let i = 0; i < N; i++) {
    const z = 0.3 + 0.7 * rand();
    flakes.push({ x: rand() * w, y: rand() * h, z, size: 0.8 + 2.4 * z, ph: rand() * TAU, v: 0.5 + 0.5 * rand() });
  }
}

// a coherent, slowly evolving wind: two long waves plus a short ripple
function wind(x, y, t) {
  return Math.sin(x * 0.0035 + t * 0.55) * 0.55
       + Math.sin(x * 0.009 - t * 0.37 + 1.3) * 0.3
       + Math.sin((x + y) * 0.016 + t * 0.9) * 0.15;
}

export default {
  name: "dead-sky-snow",
  about: "snow drifting through a moving wind field, whole banks shearing together; the beat is a gust, the highs the twinkle, the lows how fast it falls",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    if (last < 0 || t < last || t - last > 2) { reset(w, h); last = t; }
    const dt = Math.min(0.1, t - last);
    last = t;
    const gust = Math.pow(1 - c.phase, 2);
    const fall = h * (0.16 + 0.3 * c.low);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // step the flakes through the wind field
    const drift = w * 0.35 * dt;
    for (const p of flakes) {
      const wx = wind(p.x, p.y, t) * p.z + gust * 0.35 * Math.sin(p.x * 0.003 + p.ph);
      p.x += wx * drift + Math.sin(t * 1.3 + p.ph) * 0.25 * p.z * dt * 8;
      p.y += fall * p.z * p.v * dt;
      if (p.x < -4) p.x += w + 8; else if (p.x > w + 4) p.x -= w + 8;
      if (p.y > h + 2) { p.y = -2; p.x = rand() * w; }
    }

    // all the flakes in one fill, sized and dimmed by depth
    const tw = 0.5 + 0.5 * c.high;
    ctx.fillStyle = `rgba(255,253,250,${0.6 * tw + 0.25})`;
    ctx.beginPath();
    for (const p of flakes) {
      const r = p.size * (0.6 + 0.4 * Math.sin(t * 2.4 + p.ph * 3));
      ctx.moveTo(p.x + r, p.y);
      ctx.arc(p.x, p.y, r, 0, TAU);
    }
    ctx.fill();

    // a few near flakes catch more light and drift faster: a second, brighter pass
    ctx.fillStyle = `rgba(255,255,252,${0.28 + 0.3 * tw})`;
    ctx.beginPath();
    for (const p of flakes) {
      if (p.z < 0.45) continue;
      ctx.moveTo(p.x + p.size * 0.9, p.y);
      ctx.arc(p.x, p.y, p.size * 0.9, 0, TAU);
    }
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
