// dead-swarm-fireworks — every beat a shell, every shell a burst of stars.
//
// A firework is honest physics: a shell rides up on a steady motor, breaks
// near the top of its arc, and its stars fly out ballistically — gravity,
// drag, and a fade as they cool. The kick launches: each beat sends one shell
// up from the floor, its burst a chrysanthemum (a sphere of stars), a willow
// (slow, long-hanging trails) or a ring, chosen round and round. The lows
// decide how high the shell climbs before it breaks, the mids how many stars,
// the highs how bright they burn. A drop is the finale: a fan of shells at
// once. The whole sky of it is a pure function of the beat schedule, so any
// frame can be drawn from scratch. Light on nothing: the sky between the
// stars stays the scene.

const TAU = Math.PI * 2;
const GRAV = 340;              // px/s² at 960x540
const DRAG = 0.5;              // stars' linear drag
const MAX_STARS = 1100;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  let lo = 0, hi = beats.length;
  while (lo < hi) { const m = (lo + hi) >> 1; if (beats[m] <= t) lo = m + 1; else hi = m; }
  const b = lo - 1;
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full), at: (tt) => lerpAt(r, tt) };
}

function lerpAt(r, tt) {
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, tt * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const L = (a) => a[i] + (a[j] - a[i]) * f;
  return { low: L(e.low), mid: L(e.mid), high: L(e.high), full: L(e.full) };
}

function lastDrop(r, t) {
  let out = null, n = -1;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { out = m; n++; } }
  return out && { ...out, age: t - out.t, n };
}

const hash = (n) => { const x = Math.sin(n * 127.1) * 43758.5453; return x - Math.floor(x); };

let glow = null;
function makeGlow() {
  const S = 32;
  const cv = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(S, S) : Object.assign(document.createElement("canvas"), { width: S, height: S });
  const g2 = cv.getContext("2d");
  const g = g2.createRadialGradient(S / 2, S / 2, 0, S / 2, S / 2, S / 2);
  g.addColorStop(0, "rgba(255,253,248,1)");
  g.addColorStop(0.3, "rgba(255,250,240,0.4)");
  g.addColorStop(1, "rgba(255,248,235,0)");
  g2.fillStyle = g;
  g2.fillRect(0, 0, S, S);
  return cv;
}

// A launch: where a shell leaves the floor, how hard, when it breaks — all
// decided by its index, so the sky is the same drawn from any frame.
function launch(n, w, h, en, S, G) {
  const kind = ((n % 3) + 3) % 3;
  const x = w * (0.15 + 0.7 * hash(n * 2.9));
  const climb = 0.45 + 0.45 * en.low;
  const vy = -(320 + 380 * climb) * S;
  const fuse = (-vy / G) * (0.6 + 0.22 * hash(n * 1.1));
  return { x, vy, fuse, kind, count: 40 + Math.round(70 * en.mid), heat: 0.5 + 0.6 * en.high, n };
}

// A star's place under gravity and linear drag has a closed form.
function starAt(x, y, vx0, vy0, dt, G) {
  const k = DRAG, e = Math.exp(-k * dt);
  return {
    x: x + vx0 / k * (1 - e),
    y: y + (vy0 + G / k) / k * (1 - e) - G / k * dt,
    vx: vx0 * e,
    vy: (vy0 + G / k) * e - G / k,
  };
}

export default {
  name: "dead-swarm-fireworks",
  about: "every beat a shell: it climbs on the lows, breaks into stars under gravity and drag; a drop is the finale, a fan of shells at once",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);
    if (!glow) glow = makeGlow();
    const beatLen = 60 / r.bpm;
    const S = h / 540;               // the physics is written for a 540-tall frame
    const G = GRAV * S;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // Every launch of the last few seconds, live or already broken, drawn
    // from the schedule: the recent beats, and the last drop's finale fan.
    const launches = [];
    const firstBeat = Math.max(0, c.beat - Math.ceil(4.5 / beatLen));
    for (let b = firstBeat; b <= c.beat; b++) {
      const tb = r.beats[b];
      // a beat just after a drop is silent: the finale covers it
      if (d && tb > d.t && tb - d.t < 1) continue;
      launches.push({ t: tb, ...launch(b, w, h, lerpAt(r, tb), S, G) });
    }
    if (d && d.age < 5) {
      for (let s = 0; s < 5; s++) {
        const x = w * (0.12 + 0.76 * s / 4);
        const climb = 0.6 + 0.4 * hash(s * 3.3 + d.n);
        const vy = -(360 + 340 * climb) * S;
        const fuse = 0.55 + 0.35 * s / 4 + 0.15 * hash(s + d.n * 7);
        launches.push({ t: d.t, x, vy, fuse, kind: s % 3, count: 90, heat: 1.1, n: 1000 + s + d.n * 10 });
      }
    }

    let starsDrawn = 0;
    const trails = [];
    for (const L of launches) {
      const age = t - L.t;
      if (age < 0 || age > 6) continue;
      if (age < L.fuse) {
        // the climbing shell: gravity alone, a bright point and a comet tail
        const y = h + 8 + L.vy * age + 0.5 * GRAV * age * age;
        const vNow = L.vy + GRAV * age;
        ctx.strokeStyle = "rgba(255,246,230,0.55)";
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.moveTo(L.x, y - Math.min(0, vNow) * 0.05);
        ctx.lineTo(L.x, y);
        ctx.stroke();
        ctx.globalAlpha = 0.9;
        ctx.drawImage(glow, L.x - 5 * S, y - 5 * S, 10 * S, 10 * S);
        ctx.globalAlpha = 1;
      } else {
        // the break: its stars, each from its own end of the burst
        const bt = age - L.fuse;
        const bx = L.x, by = h + 8 + L.vy * L.fuse + 0.5 * GRAV * L.fuse * L.fuse;
        for (let i = 0; i < L.count && starsDrawn < MAX_STARS; i++) {
          let a, sp;
          if (L.kind === 2) { a = TAU * i / L.count; sp = (200 + 30 * hash(i + L.n)) * S; }
          else { a = TAU * hash(i * 3.7 + L.n); sp = (L.kind === 1 ? 90 : 210) * Math.sqrt(hash(i * 1.3 + L.n * 7)) * S; }
          const life = (L.kind === 1 ? 2.6 : 1.6) * (0.7 + 0.6 * hash(i * 7.7 + L.n));
          if (bt > life) continue;
          const vx0 = Math.cos(a) * sp, vy0 = Math.sin(a) * sp - (L.kind === 1 ? 40 * S : 0);
          const p = starAt(bx, by, vx0, vy0, bt, G);
          const k = 1 - bt / life;
          const b = L.heat * (0.65 + 0.35 * hash(i * 5.1 + L.n)) * k * k;
          if (b < 0.03) continue;
          if (L.kind === 1 && b > 0.05) {
            trails.push([p.x, p.y, p.x - p.vx * 0.06, p.y - p.vy * 0.06]);
          }
          const rad = Math.max(1.2, (2.5 + 4 * b) * S);
          ctx.globalAlpha = Math.min(1, b);
          ctx.drawImage(glow, p.x - rad, p.y - rad, rad * 2, rad * 2);
          starsDrawn++;
        }
      }
    }
    ctx.globalAlpha = 1;
    if (trails.length) {
      ctx.strokeStyle = "rgba(255,240,225,0.4)";
      ctx.lineWidth = 1.1;
      ctx.beginPath();
      for (const [x0, y0, x1, y1] of trails) { ctx.moveTo(x0, y0); ctx.lineTo(x1, y1); }
      ctx.stroke();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
