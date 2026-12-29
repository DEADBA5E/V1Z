// dead-sky-dust — dust drifting in a shaft of light. A soft beam slants down
// from the top; motes wander through it on slow air currents and scatter the
// light, brighter the nearer the shaft's core and the higher they sit. The mids
// set the beam's strength, the highs the motes' twinkle, the lows their drift,
// and a drop stirs the dust out and lets it settle back in.

const TAU = Math.PI * 2;
const N = 120;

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

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

let motes = null, last = -1;

function reset(w, h) {
  rng(0x44555354);
  motes = [];
  for (let i = 0; i < N; i++) {
    motes.push({ x: 0.2 * w + rand() * 0.6 * w, y: rand() * h, ph: rand() * TAU, v: 0.4 + 0.6 * rand(), s: 0.6 + 1.6 * rand() });
  }
}

export default {
  name: "dead-sky-dust",
  about: "dust drifting in a shaft of light: motes wander the beam and scatter it, brighter near its core; the mids set the beam, the highs the twinkle, a drop stirs the dust",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    if (last < 0 || t < last || t - last > 2) { reset(w, h); last = t; }
    const dt = Math.min(0.1, t - last);
    last = t;
    const d = lastDrop(r, t);
    const stir = d && d.age < 0.8 ? 1 - d.age / 0.8 : 0;

    // the beam: a wedge from a source above-left, slanting down across the room
    const sx = w * (0.22 + 0.06 * c.mid), sy = -h * 0.12;
    const ex = w * (0.62 + 0.08 * Math.sin(t * 0.3)), ey = h * 1.05;
    const beamA = 0.1 + 0.14 * c.mid;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the shaft of light
    const dx = ex - sx, dy = ey - sy;
    const L = Math.hypot(dx, dy);
    const nx = -dy / L, ny = dx / L;
    const half = w * (0.06 + 0.17 * c.mid);
    const g = ctx.createLinearGradient(sx, sy, ex, ey);
    g.addColorStop(0, `rgba(255,253,246,${beamA + 0.05})`);
    g.addColorStop(1, "rgba(255,250,240,0)");
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.moveTo(sx + nx * half, sy + ny * half);
    ctx.lineTo(ex + nx * half * 2.2, ey + ny * half * 2.2);
    ctx.lineTo(ex - nx * half * 2.2, ey - ny * half * 2.2);
    ctx.lineTo(sx - nx * half, sy - ny * half);
    ctx.closePath();
    ctx.fill();

    // step the motes: slow wandering plus a faint upward current, steered back into the beam
    const drift = (0.3 + 0.8 * c.low) * dt * 30;
    for (const p of motes) {
      const wx = Math.sin(t * 0.5 + p.ph) * 0.5 + Math.sin(t * 0.21 + p.ph * 2) * 0.5;
      p.x += wx * drift * p.v;
      p.y += (-0.25 + 0.5 * Math.sin(t * 0.4 + p.ph * 1.7)) * drift * p.v;
      // keep it inside the wedge: push back toward the centreline
      const px = p.x - sx, py = p.y - sy;
      const along = (px * dx + py * dy) / (L * L);
      const clx = sx + dx * along, cly = sy + dy * along;
      const off = Math.hypot(p.x - clx, p.y - cly);
      const limit = half * (1 + along * 1.2);
      if (off > limit) {
        const back = (off - limit) / Math.max(0.001, off);
        p.x -= (p.x - clx) * back;
        p.y -= (p.y - cly) * back;
      }
      if (p.x < 0 || p.x > w || p.y < -4 || p.y > h + 2) { p.x = 0.2 * w + rand() * 0.6 * w; p.y = rand() * h; }
    }

    // the motes, one fill, brightness by size and distance from the core
    const tw = 0.4 + 0.6 * c.high;
    ctx.fillStyle = `rgba(255,254,250,${0.6 * tw + 0.2})`;
    ctx.beginPath();
    for (const p of motes) {
      const px = p.x - sx, py = p.y - sy;
      const along = (px * dx + py * dy) / (L * L);
      const clx = sx + dx * along, cly = sy + dy * along;
      const off = Math.min(1, Math.hypot(p.x - clx, p.y - cly) / Math.max(1, half));
      const r = Math.max(0.4, p.s * (0.55 + 0.7 * (1 - off)) * (1 + 0.35 * Math.sin(t * 3 + p.ph * 5)));
      ctx.moveTo(p.x + r, p.y);
      ctx.arc(p.x, p.y, r, 0, TAU);
    }
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
