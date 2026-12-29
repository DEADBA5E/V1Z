// dead-sky-rain — rain that falls at each drop's own terminal speed and breaks
// into splash rings where it lands. The bass is the rain's rate and force, the
// mids are a crosswind that slants the streaks, and a drop throws the sky open:
// a burst of fresh drops, longer streaks and bright splashes on the ground.

const TAU = Math.PI * 2;
const DROPS = 110;

let seed = 0x9e3779b9;
function rand() {
  seed ^= seed << 13; seed >>>= 0; seed ^= seed >>> 17; seed ^= seed << 5; seed >>>= 0;
  return seed / 4294967296;
}
function rng(n) { seed = (0x9e3779b9 ^ (n * 2654435761)) >>> 0; }

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz;
  const at = (tt) => { const u = Math.max(0, Math.min(e.full.length - 1, tt * hz)); const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i; return (a) => a[i] + (a[j] - a[i]) * f; };
  return { beat: b, phase, bar, low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

let drops = null, splashes = [], last = -1;

function reset(w, h) {
  rng(0x5241494e);
  drops = [];
  for (let i = 0; i < DROPS; i++) {
    drops.push({ x: rand() * w, y: rand() * h, v: 0.55 + 0.45 * rand(), a: 0.3 + 0.45 * rand(), l: 0.4 + 0.6 * rand() });
  }
  splashes = [];
}

export default {
  name: "dead-sky-rain",
  about: "rain at each drop's own terminal speed, breaking into splash rings where it lands; the bass is the rain, the mids a crosswind, a drop throws the sky open",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    if (last < 0 || t < last || t - last > 2) { reset(w, h); last = t; }
    const dt = Math.min(0.1, t - last);
    last = t;
    const d = lastDrop(r, t);
    const burst = d && d.age < 0.6 ? 1 - d.age / 0.6 : 0;
    const rain = 0.3 + 1.5 * c.low + 0.6 * burst;
    const wind = (c.mid - 0.5) * 0.8;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // step the drops
    const fall = h * (0.9 + 1.1 * rain) * (1 + burst);
    for (const p of drops) {
      p.y += dt * fall * p.v;
      p.x += dt * wind * h * 0.5;
      if (p.x < -4) p.x += w + 8; else if (p.x > w + 4) p.x -= w + 8;
      if (p.y > h + 2) {
        if (splashes.length < 22) splashes.push({ x: p.x, y: h - 2, age: 0, r: (10 + 16 * p.v) * (1 + burst) });
        p.y = -p.l * h * 0.18 - rand() * h * 0.15;
        p.x = rand() * w;
        p.v = 0.55 + 0.45 * rand();
      }
    }

    // the streaks, one path
    const len = h * (0.1 + 0.12 * c.full) * (1 + 0.8 * burst);
    const slant = wind * len * 2.2;
    ctx.strokeStyle = `rgba(255,252,248,${0.55 + 0.25 * c.high})`;
    ctx.lineWidth = 1.3;
    ctx.beginPath();
    for (const p of drops) {
      ctx.moveTo(p.x, p.y);
      ctx.lineTo(p.x - slant, p.y - len * (0.55 + 0.85 * p.l));
    }
    ctx.stroke();

    // the splash rings
    for (let i = splashes.length - 1; i >= 0; i--) {
      const s = splashes[i];
      const k = s.age / 0.5;
      if (k >= 1) { splashes.splice(i, 1); continue; }
      const rr = s.r * (0.25 + 0.75 * k);
      const a = 0.7 * (1 - k) * (1 - k);
      ctx.strokeStyle = `rgba(255,255,252,${a})`;
      ctx.lineWidth = Math.max(0.7, 2 * (1 - k));
      ctx.beginPath();
      ctx.ellipse(s.x, s.y, rr, Math.max(1, rr * 0.22), 0, 0, TAU);
      ctx.stroke();
      s.age += dt;
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
