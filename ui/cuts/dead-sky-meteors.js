// dead-sky-meteors — a meteor shower from one radiant. Every meteor's path is a
// line away from the radiant (parallel dust in space seen in perspective), its
// head bright and its tail a tapering ablation trail. The full band raises the
// rate, the highs sharpen the trails, and a drop fires a burst with one bright
// fireball that burns long and curves a little as it falls.

const TAU = Math.PI * 2;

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

let meteors = [], last = -1, spawned = false, acc = 0;

function spawn(w, h, t, fireball, age) {
  // the radiant: a fixed point the shower pours from, drifting very slowly
  const rx = w * (0.3 + 0.05 * Math.sin(t * 0.05));
  const ry = h * (0.14 + 0.03 * Math.cos(t * 0.04));
  // meteors fan out from the radiant, weighted toward falling (down-right/left)
  const ang = fireball ? (Math.PI * 0.5 + (rand() - 0.5) * 0.6) : (Math.PI * 0.35 + rand() * 1.9);
  const sp = h * (1.1 + 0.7 * rand()) * (fireball ? 1.4 : 1);
  const off = fireball ? 12 : 6 + rand() * 30;
  const m = {
    x: rx + Math.cos(ang) * off, y: ry + Math.sin(ang) * off,
    vx: Math.cos(ang) * sp, vy: Math.sin(ang) * sp,
    age: 0, life: (fireball ? 1.7 + rand() * 0.8 : 1.0 + rand() * 0.8),
    fire: fireball,
  };
  if (age > 0) { m.age = age; m.x += m.vx * age; m.y += m.vy * age; }
  meteors.push(m);
}

export default {
  name: "dead-sky-meteors",
  about: "a meteor shower from one radiant: parallel dust seen in perspective, each a bright head and a tapering trail; the full band raises the rate, a drop fires a burst and one long fireball",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    if (last < 0 || t < last || t - last > 2) { meteors = []; spawned = false; acc = 0; rng(0x4d455445); last = t; }
    const dt = Math.min(0.1, t - last);
    last = t;
    const d = lastDrop(r, t);

    // the drop's burst: a flurry and a fireball, once
    if (d && d.age < 0.5 && !spawned) {
      for (let i = 0; i < 7; i++) spawn(w, h, t, false, 0);
      spawn(w, h, t, true, 0);
      spawned = true;
    } else if (!d || d.age > 2) {
      spawned = false;
    }

    // the steady rate, carried by the music (accumulated, so the first frame is seeded)
    if (!meteors.length) {
      for (let i = 0; i < 5; i++) spawn(w, h, t, false, rand() * 1.6);
    }
    const rate = 1.1 + 3.2 * c.full;
    acc += rate * dt;
    while (acc >= 1) { spawn(w, h, t, false, 0); acc -= 1; }

    // step
    for (let i = meteors.length - 1; i >= 0; i--) {
      const m = meteors[i];
      m.x += m.vx * dt;
      m.y += m.vy * dt;
      m.age += dt;
      const fade = 1 - m.age / m.life;
      if (fade <= 0 || m.x < -w * 0.4 || m.x > w * 1.4 || m.y < -h * 0.4 || m.y > h * 1.4) meteors.splice(i, 1);
    }

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // a faint glow at the radiant, where the shower pours from
    const rx = w * (0.3 + 0.05 * Math.sin(t * 0.05));
    const ry = h * (0.14 + 0.03 * Math.cos(t * 0.04));
    const rg = ctx.createRadialGradient(rx, ry, 0, rx, ry, h * 0.2);
    rg.addColorStop(0, `rgba(255,253,246,${0.14 + 0.1 * c.full})`);
    rg.addColorStop(1, "rgba(255,250,240,0)");
    ctx.fillStyle = rg;
    ctx.beginPath();
    ctx.arc(rx, ry, h * 0.2, 0, TAU);
    ctx.fill();

    for (const m of meteors) {
      const fade = Math.max(0, 1 - m.age / m.life);
      const env = fade > 0.7 ? 1 : fade / 0.7;
      const tailLen = (m.fire ? 0.7 : 0.5) * h * fade;
      const sp = Math.hypot(m.vx, m.vy);
      const ux = m.vx / sp, uy = m.vy / sp;
      const px = -uy, py = ux;
      const w0 = (m.fire ? 7 : 4.5) * fade;
      const tx = m.x - ux * tailLen, ty = m.y - uy * tailLen;
      const g = ctx.createLinearGradient(m.x, m.y, tx, ty);
      g.addColorStop(0, `rgba(255,255,255,${(m.fire ? 0.95 : 0.8) * env})`);
      g.addColorStop(0.4, `rgba(255,252,244,${(m.fire ? 0.5 : 0.4) * env})`);
      g.addColorStop(1, "rgba(255,250,240,0)");
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.moveTo(m.x + px * w0, m.y + py * w0);
      ctx.lineTo(tx + px * w0 * 0.15, ty + py * w0 * 0.15);
      ctx.lineTo(tx - px * w0 * 0.15, ty - py * w0 * 0.15);
      ctx.lineTo(m.x - px * w0, m.y - py * w0);
      ctx.closePath();
      ctx.fill();

      // the head
      ctx.fillStyle = `rgba(255,255,252,${(m.fire ? 0.95 : 0.8) * env})`;
      ctx.beginPath();
      ctx.arc(m.x, m.y, (m.fire ? 4 : 2.4) * (0.5 + 0.5 * fade), 0, TAU);
      ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
