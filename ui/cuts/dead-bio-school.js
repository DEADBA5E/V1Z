// dead-bio-school — a school of fish: sixty small line-art fish that steer by
// three local rules (align with the neighbours you can see, hold together, and
// keep a little apart) — the same local rules of the Vicsek model of
// collective motion, where order emerges from each fish only watching the few
// beside it. The school wanders as one body; the full band sets its speed, the
// lows how tight it schools. On a drop the school scatters — every fish breaks
// away at once — and then the rules draw it back together again. Light on
// nothing: only the fish sit over MilkDrop.

const TAU = Math.PI * 2;
const hash = (n) => { const x = Math.sin(n * 127.1) * 43758.5453; return x - Math.floor(x); };

function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, u = Math.max(0, Math.min(e.full.length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const N = 60;
const WARM = 2;   // seconds simulated on first draw, so a picture is a live school
let px = null, py = null, vx = null, vy = null, last = -1, seededFor = -1, tick = 0;

function init(w, h, seed) {
  px = new Float32Array(N); py = new Float32Array(N); vx = new Float32Array(N); vy = new Float32Array(N);
  let s = (0x9e3779b9 ^ (seed * 2654435761)) >>> 0;
  const rnd = () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
  const cx = w / 2, cy = h / 2, spread = Math.min(w, h) * 0.16;
  for (let i = 0; i < N; i++) {
    // start as one loose school, so the rules have something to hold together
    px[i] = cx + (rnd() - 0.5) * 2 * spread;
    py[i] = cy + (rnd() - 0.5) * 2 * spread;
    const a = rnd() * TAU, sp = 30 + 26 * rnd();
    vx[i] = Math.cos(a) * sp; vy[i] = Math.sin(a) * sp;
  }
  tick = 0;
}

function step(w, h, radius, align, cohere, sep, speed, noise) {
  const R2 = radius * radius;
  // the whole school's centre, so a loose group holds together as one body
  let gx = 0, gy = 0;
  for (let i = 0; i < N; i++) { gx += px[i]; gy += py[i]; }
  gx /= N; gy /= N;
  const nvx = new Float32Array(N), nvy = new Float32Array(N);
  for (let i = 0; i < N; i++) {
    let ax = 0, ay = 0, cx = 0, cy = 0, sx = 0, sy = 0, n = 0;
    for (let j = 0; j < N; j++) {
      if (j === i) continue;
      const dx = px[j] - px[i], dy = py[j] - py[i];
      const d2 = dx * dx + dy * dy;
      if (d2 > R2) continue;
      n++;
      ax += vx[j]; ay += vy[j];
      cx += px[j]; cy += py[j];
      if (d2 > 1) { const inv = 1 / Math.sqrt(d2); sx -= dx * inv; sy -= dy * inv; }
    }
    let nvxx = vx[i], nvyy = vy[i];
    nvxx += 0.0025 * (gx - px[i]);       // hold together as one school
    nvyy += 0.0025 * (gy - py[i]);
    if (n > 0) {
      nvxx += align * (ax / n - vx[i]) + cohere * (cx / n - px[i]) + sep * sx;
      nvyy += align * (ay / n - vy[i]) + cohere * (cy / n - py[i]) + sep * sy;
    }
    const steer = (p, L, m) => (p < m ? (m - p) : p > L - m ? (L - m - p) : 0);
    nvxx += steer(px[i], w, w * 0.15) * 2.2;
    nvyy += steer(py[i], h, h * 0.15) * 2.2;
    nvxx += noise * (hash(i * 13 + tick * 1.7) - 0.5) * 90;
    nvyy += noise * (hash(i * 29 + tick * 1.7) - 0.5) * 90;
    const sp = Math.hypot(nvxx, nvyy);
    if (sp > speed) { nvxx *= speed / sp; nvyy *= speed / sp; }
    nvx[i] = nvxx; nvy[i] = nvyy;
  }
  for (let i = 0; i < N; i++) { vx[i] = nvx[i]; vy[i] = nvy[i]; }
}

function dropIndex(r, t) {
  let n = -1;
  for (let i = 0; i < r.moments.length; i++) { if (r.moments[i].t > t) break; if (r.moments[i].kind === "drop") n = i; }
  return n;
}

export default {
  name: "dead-bio-school",
  about: "a school of fish moving by the Vicsek rules of collective motion; the full band sets its speed, the lows tighten it, a drop scatters it and the rules gather it back",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const drop = dropIndex(r, t);
    const beatLen = 60 / r.bpm;

    if (last < 0 || t < last || t - last > 1) {
      init(w, h, Math.round(t * 10));
      seededFor = drop;
      last = t - WARM;
      tick = Math.round((t - WARM) * 60);
    }
    if (drop !== seededFor) {
      // a drop scatters the school: every fish bolts outward
      const cx = w / 2, cy = h / 2;
      for (let i = 0; i < N; i++) {
        const dx = px[i] - cx, dy = py[i] - cy;
        const d = Math.hypot(dx, dy) || 1;
        vx[i] = (dx / d) * 260 + (hash(i + drop * 61) - 0.5) * 90;
        vy[i] = (dy / d) * 260 + (hash(i + drop * 37) - 0.5) * 90;
      }
      seededFor = drop;
    }

    let owed = t - last;
    last = t;
    const dt = 1 / 60;
    const radius = Math.min(w, h) * (0.2 + 0.08 * c.low);
    const speed = 55 + 75 * c.full;
    const noise = 0.05 + 0.35 * c.high;
    let guard = 0;
    while (owed > 1e-6 && guard++ < 600) {
      step(w, h, radius, 0.16, 0.006, 0.34, speed, noise);
      for (let i = 0; i < N; i++) { px[i] += vx[i] * dt; py[i] += vy[i] * dt; }
      tick++;
      owed -= dt;
    }

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";
    ctx.strokeStyle = "rgba(255,255,252,0.82)";
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    for (let i = 0; i < N; i++) {
      const a = Math.atan2(vy[i], vx[i]);
      const L = 6 + 4 * Math.min(1, Math.hypot(vx[i], vy[i]) / speed);
      const tx = px[i] - Math.cos(a) * L, ty = py[i] - Math.sin(a) * L;
      ctx.moveTo(tx, ty);
      ctx.lineTo(px[i], py[i]);
      ctx.moveTo(tx, ty);
      ctx.lineTo(tx + Math.cos(a + 2.5) * L * 0.6, ty + Math.sin(a + 2.5) * L * 0.6);
      ctx.moveTo(tx, ty);
      ctx.lineTo(tx + Math.cos(a - 2.5) * L * 0.6, ty + Math.sin(a - 2.5) * L * 0.6);
    }
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
