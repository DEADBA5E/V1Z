// dead-sky-warp — a starfield at warp. Stars live in three dimensions around the
// viewer and rush past; perspective projects each to a streak that runs outward
// from the vanishing point, longer and brighter the nearer the fly-by. The bass
// is the warp speed, the highs sharpen the streaks, and a drop is the jump to
// light speed: the stars stretch to threads and a soft glow fills the centre.

const DROPS_ = 320;
const NEAR = 0.3, FAR = 12;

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

let stars = null, last = -1;

function reset(w, h) {
  rng(0x57415250);
  stars = [];
  for (let i = 0; i < DROPS_; i++) {
    const z = NEAR + (FAR - NEAR) * rand();
    stars.push({ x: (rand() * 2 - 1) * 1.05 * z, y: (rand() * 2 - 1) * 0.62 * z, z, v: 0.6 + 0.8 * rand() });
  }
}

export default {
  name: "dead-sky-warp",
  about: "a starfield at warp: stars in three dimensions rush past and perspective streaks them outward from the vanishing point; the bass is the speed, a drop is the jump to light speed",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    if (last < 0 || t < last || t - last > 2) { reset(w, h); last = t; }
    const dt = Math.min(0.1, t - last);
    last = t;
    const d = lastDrop(r, t);
    const jump = d && d.age < 0.7 ? 1 - d.age / 0.7 : 0;
    const warp = (0.35 + 2.6 * c.low) * (1 + 3 * jump);
    const f = Math.min(w, h) * 0.9;
    const cx = w / 2, cy = h / 2;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const dz = warp * dt;
    // each star streaks a fixed fraction of its distance from the centre, so
    // near and far stars both read as radial threads (the classic warp field)
    const stretch = Math.min(0.45, warp * 0.11);
    ctx.lineCap = "round";
    // far stars: a dim, thin field
    ctx.strokeStyle = `rgba(255,253,250,${0.45 + 0.16 * c.high})`;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (const p of stars) {
      if (p.z < 3) continue;
      const prevZ = p.z * (1 + stretch);
      ctx.moveTo(cx + (p.x / prevZ) * f, cy + (p.y / prevZ) * f);
      ctx.lineTo(cx + (p.x / p.z) * f, cy + (p.y / p.z) * f);
    }
    ctx.stroke();
    // near stars: bright, long streaks
    ctx.strokeStyle = `rgba(255,255,252,${0.72 + 0.24 * c.high})`;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    for (const p of stars) {
      if (p.z >= 3) continue;
      const prevZ = p.z * (1 + stretch);
      ctx.moveTo(cx + (p.x / prevZ) * f, cy + (p.y / prevZ) * f);
      ctx.lineTo(cx + (p.x / p.z) * f, cy + (p.y / p.z) * f);
    }
    ctx.stroke();
    ctx.lineCap = "butt";
    // step the stars
    for (const p of stars) {
      p.z -= dz * (0.6 + 0.8 * p.v);
      if (p.z < NEAR) {
        p.z = FAR;
        p.x = (rand() * 2 - 1) * 1.05 * p.z;
        p.y = (rand() * 2 - 1) * 0.62 * p.z;
        p.v = 0.6 + 0.8 * rand();
      }
    }

    // the jump: a soft glow at the vanishing point, not a full-frame flash
    if (jump > 0) {
      const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, Math.min(w, h) * 0.4);
      g.addColorStop(0, `rgba(255,255,250,${0.5 * jump})`);
      g.addColorStop(1, "rgba(255,250,240,0)");
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(cx, cy, Math.min(w, h) * 0.4, 0, Math.PI * 2);
      ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
