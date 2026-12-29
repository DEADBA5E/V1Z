// dead-swarm-murmuration — a starling flock wheeling over the scene.
//
// A few hundred birds, each a Reynolds boid: separation from the nearest
// neighbours, alignment with their heading, cohesion toward the local centre,
// and a pull home to the room's middle. Out of those three urges comes the
// thing a winter sky does: the flock pours through itself, splits round a
// nothing and rejoins. Each bird is drawn as one short stroke along its
// heading, the flock a drift of strokes; the lows pull the flock tight, the
// highs sharpen its turning, every beat lands as a pulse that bends the flock
// round the centre, and a drop is the peregrine: the birds burst outward from
// where they were and find each other again. Light on nothing: only the
// strokes are drawn.

const TAU = Math.PI * 2;
const N = 420;               // birds
const R_SEP = 9, R_NB = 34;  // separation and neighbour radii (px at 960x540)
const V_MAX = 200, V_MIN = 70; // px/s
const STEER = 260;           // max steering accel

let px, py, vx, vy;          // position and velocity
let last = -1, cell = null, burstFor = -2;  // cell: spatial hash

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
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null, n = -1;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { out = m; n++; } }
  return out && { ...out, age: t - out.t, n };
}

const hash = (n) => { const x = Math.sin(n * 127.1) * 43758.5453; return x - Math.floor(x); };

function seed(w, h, n) {
  let s = (0x9e3779b9 ^ (n * 2654435761)) >>> 0;
  const next = () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
  px = new Float32Array(N); py = new Float32Array(N);
  vx = new Float32Array(N); vy = new Float32Array(N);
  for (let i = 0; i < N; i++) {
    // start as a loose cloud off-centre, headings agreed: a flock already
    px[i] = w * (0.3 + 0.4 * next()); py[i] = h * (0.3 + 0.4 * next());
    const a = next() * TAU;
    vx[i] = Math.cos(a) * 120; vy[i] = Math.sin(a) * 120;
  }
  cell = new Map();
}

// One fixed step of the flock. k: { tight, turn, pulse, cx, cy } — the music's hands.
function step(dt, w, h, k) {
  const cx = w * k.cx, cy = h * k.cy;
  const sep2 = R_SEP * R_SEP, nb2 = R_NB * R_NB;
  // spatial hash, cell = neighbour radius
  cell.clear();
  for (let i = 0; i < N; i++) {
    const key = ((px[i] / R_NB) | 0) * 4096 + ((py[i] / R_NB) | 0);
    let b = cell.get(key);
    if (!b) cell.set(key, b = []);
    b.push(i);
  }
  const nvx = step._ax || (step._ax = new Float32Array(N));
  const nvy = step._ay || (step._ay = new Float32Array(N));
  for (let i = 0; i < N; i++) {
    const x = px[i], y = py[i];
    let sx = 0, sy = 0, ax = 0, ay = 0, hx = 0, hy = 0, nsep = 0, nnb = 0;
    const gx = (x / R_NB) | 0, gy = (y / R_NB) | 0;
    for (let dx = -1; dx <= 1; dx++) for (let dy = -1; dy <= 1; dy++) {
      const b = cell.get((gx + dx) * 4096 + (gy + dy));
      if (!b) continue;
      for (let q = 0; q < b.length; q++) {
        const j = b[q];
        if (j === i) continue;
        const ox = x - px[j], oy = y - py[j], d2 = ox * ox + oy * oy;
        if (d2 > nb2) continue;
        nnb++;
        hx += vx[j]; hy += vy[j];
        ax += px[j]; ay += py[j];
        if (d2 < sep2 && d2 > 1e-6) { const w2 = 1 / d2; sx += ox * w2; sy += oy * w2; nsep++; }
      }
    }
    let fx = 0, fy = 0;
    if (nsep) { fx += sx * 900; fy += sy * 900; }
    if (nnb) {
      // alignment: steer toward the neighbours' mean heading
      const hm = Math.hypot(hx, hy);
      if (hm > 1e-6) { fx += (hx / hm * V_MAX - vx[i]) * 2.4 * k.turn; fy += (hy / hm * V_MAX - vy[i]) * 2.4 * k.turn; }
      // cohesion: ease toward the local centre
      fx += (ax / nnb - x) * 2.2 * k.tight; fy += (ay / nnb - y) * 2.2 * k.tight;
    }
    // home: a soft pull to the room's middle, and round it on a beat
    const hx0 = cx - x, hy0 = cy - y, hd = Math.hypot(hx0, hy0) || 1;
    fx += (hx0 / hd) * (18 + 26 * k.tight) * (hd / 200);
    fy += (hy0 / hd) * (18 + 26 * k.tight) * (hd / 200);
    // the beat's pulse: a swirl round the centre
    if (k.pulse > 0.01) { fx += (-hy0 / hd) * k.pulse * 190; fy += (hx0 / hd) * k.pulse * 190; }
    const fm = Math.hypot(fx, fy);
    if (fm > STEER) { fx = fx / fm * STEER; fy = fy / fm * STEER; }
    nvx[i] = vx[i] + fx * dt; nvy[i] = vy[i] + fy * dt;
  }
  for (let i = 0; i < N; i++) {
    let vx2 = nvx[i], vy2 = nvy[i];
    const sp = Math.hypot(vx2, vy2) || 1;
    const want = Math.max(V_MIN, Math.min(V_MAX, sp));
    vx2 = vx2 / sp * want; vy2 = vy2 / sp * want;
    vx[i] = vx2; vy[i] = vy2;
    px[i] += vx2 * dt; py[i] += vy2 * dt;
    // the room's walls: a soft turn back
    const m = 40;
    if (px[i] < m) vx[i] += (m - px[i]) * 6 * dt * 60; if (px[i] > w - m) vx[i] -= (px[i] - (w - m)) * 6 * dt * 60;
    if (py[i] < m) vy[i] += (m - py[i]) * 6 * dt * 60; if (py[i] > h - m) vy[i] -= (py[i] - (h - m)) * 6 * dt * 60;
  }
}

export default {
  name: "dead-swarm-murmuration",
  about: "a starling flock wheeling over the scene: separation, alignment, cohesion; the lows pull it tight, the beat bends it round the room, a drop bursts it and it finds itself again",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);
    const dn = d ? d.n : -1;

    if (last < 0 || t < last || t - last > 2) {
      seed(w, h, dn + 1);
      // a cold start is run in: a few seconds at a resting hand, so the first
      // frame is already a flock and not a scatter
      const k = { tight: 0.9, turn: 1.0, pulse: 0, cx: 0.5, cy: 0.5 };
      for (let s = 0; s < 300; s++) step(1 / 60, w, h, k);
    }
    // a drop is the peregrine's stoop: burst outward from the centre, once
    if (d && d.age < 0.12 && burstFor !== dn) {
      burstFor = dn;
      for (let i = 0; i < N; i++) {
        const dx = px[i] - w / 2, dy = py[i] - h / 2, m = Math.hypot(dx, dy) || 1;
        const j = hash(i * 7.13 + dn * 3.7) - 0.5;
        vx[i] += (dx / m) * 320 + j * 240;
        vy[i] += (dy / m) * 320 + (hash(i * 3.71 + dn * 1.3) - 0.5) * 240;
      }
    }
    // run the flock at a fixed 120 steps a second so it is the same on any frame rate
    let dt = Math.min(0.1, t - last);
    last = t;
    if (dt > 0) {
      const k = {
        tight: 0.55 + 1.5 * c.low,
        turn: 0.7 + 1.1 * c.high,
        pulse: Math.pow(1 - c.phase, 3) * (0.35 + 0.65 * c.full),
        cx: 0.5 + 0.16 * Math.sin(t * 0.11),
        cy: 0.5 + 0.13 * Math.cos(t * 0.083),
      };
      let acc = dt;
      while (acc > 1e-4) { const s = Math.min(acc, 1 / 120); step(s, w, h, k); acc -= s; }
    }

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    // each bird one stroke along its heading; the flock is the sum
    ctx.strokeStyle = "rgba(255,250,242,0.5)";
    ctx.lineWidth = 1.4;
    ctx.lineCap = "round";
    ctx.beginPath();
    for (let i = 0; i < N; i++) {
      const sp = Math.hypot(vx[i], vy[i]) || 1;
      const L = 3.5 + 3.5 * (sp / V_MAX);
      const ux = vx[i] / sp, uy = vy[i] / sp;
      ctx.moveTo(px[i] - ux * L, py[i] - uy * L);
      ctx.lineTo(px[i] + ux * L, py[i] + uy * L);
    }
    ctx.stroke();
    // the flock's heart glows faintly where it is thickest: sampled birds, bright on the beat
    ctx.fillStyle = `rgba(255,252,248,${0.25 + 0.45 * Math.pow(1 - c.phase, 2)})`;
    ctx.beginPath();
    for (let i = 0; i < N; i += 6) { ctx.moveTo(px[i] + 1.4, py[i]); ctx.arc(px[i], py[i], 1.4, 0, TAU); }
    ctx.fill();
    ctx.globalCompositeOperation = "source-over";
  },
};
