// dead-swarm-swarmalators — particles that sync and swarm at once.
//
// O'Keeffe, Hong and Strogatz's swarmalators (2017): each particle is a phase
// oscillator and a body — it is drawn toward bodies whose phase is like its
// own and repelled up close, while its phase is tugged toward its nearer
// neighbours'. Neither syncing nor swarming alone gives this: the two
// couplings together condense the swarm into rings with phase waves running
// round them, like matched lights chasing each other on a wheel. The mids
// raise the spatial coupling J, the highs the phase coupling K; the lows spin
// the ring; a drop scatters the phases so the ring has to be woven again.
// Light on nothing: each particle one point, its brightness its phase.

const TAU = Math.PI * 2;
const N = 160;
let px, py, vx, vy, th, om;
let last = -1, wovenFor = -2;
const fx = new Float32Array(N), fy = new Float32Array(N), ft = new Float32Array(N);
const cs = new Float32Array(N), sn = new Float32Array(N);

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
  px = new Float32Array(N); py = new Float32Array(N);
  vx = new Float32Array(N); vy = new Float32Array(N);
  th = new Float32Array(N); om = new Float32Array(N);
  // born into the ring: the swarmalators' own attractor, phase on angle,
  // so a cold start is already the condensed state the couplings hold
  const R = Math.min(w, h) * 0.3;
  for (let i = 0; i < N; i++) {
    const a = TAU * i / N + 0.3 * (hash(i * 2.7 + n * 3) - 0.5);
    const rr = R * (0.85 + 0.3 * hash(i * 1.31 + n));
    px[i] = w / 2 + rr * Math.cos(a); py[i] = h / 2 + rr * Math.sin(a);
    vx[i] = -Math.sin(a) * 30; vy[i] = Math.cos(a) * 30;
    th[i] = a + 0.6 * (hash(i * 4.13 + n * 7) - 0.5);   // phase runs with the angle: the wave
    om[i] = 0.8 * (hash(i * 6.31 + n * 13) - 0.5);      // small natural spread
  }
}

export default {
  name: "dead-swarm-swarmalators",
  about: "swarmalators: particles that sync and swarm at once, condensing into a ring with phase waves running round it; the mids couple space to phase, the highs couple phase to phase, a drop scatters them",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);
    const dn = d ? d.n : -1;

    if (last < 0 || t < last || t - last > 2) seed(w, h, dn + 1);
    if (d && d.age < 0.12 && wovenFor !== dn) {
      // a drop blows the ring apart: phases scattered, bodies flung
      wovenFor = dn;
      for (let i = 0; i < N; i++) {
        th[i] = TAU * hash(i * 9.17 + dn * 31);
        const a = TAU * hash(i * 1.9 + dn);
        vx[i] += Math.cos(a) * 260; vy[i] += Math.sin(a) * 260;
      }
    }
    const dt = Math.min(0.1, Math.max(0, t - (last < 0 ? t : last)));
    last = t;

    const cx = w / 2, cy = h / 2;
    const scale = Math.min(w, h) / 540;      // work in 540-tall units
    const J = 0.4 + 1.6 * c.mid;             // spatial attraction modulated by phase likeness
    const K = 0.3 + 1.4 * c.high;            // phase coupling, stronger between neighbours
    const spin = 0.3 + 0.9 * c.low;          // the lows turn the ring
    if (dt > 0) {
      const s = Math.min(dt, 1 / 30);
      for (let i = 0; i < N; i++) { fx[i] = 0; fy[i] = 0; ft[i] = 0; }
      // the phases' sin/cos once a frame, so the N² pass is only multiplies
      for (let i = 0; i < N; i++) { cs[i] = Math.cos(th[i]); sn[i] = Math.sin(th[i]); }
      for (let i = 0; i < N; i++) {
        const ci = cs[i], si = sn[i];
        for (let j = i + 1; j < N; j++) {
          const dx = (px[j] - px[i]) / scale, dy = (py[j] - py[i]) / scale;
          const d2 = dx * dx + dy * dy;
          const dist = Math.sqrt(d2) || 1e-4;
          const ux = dx / dist, uy = dy / dist;
          // attraction × (1 + J cos Δθ), repulsion 1/r²; the pair's forces oppose
          const like = cs[j] * ci + sn[j] * si;          // cos(θj − θi)
          const sine = sn[j] * ci - cs[j] * si;          // sin(θj − θi)
          const att = (1 + J * like) * 18 - 40 / d2;
          const a = att / N;
          fx[i] += ux * a; fy[i] += uy * a;
          fx[j] -= ux * a; fy[j] -= uy * a;
          // phase tug K sin Δθ / r: antisymmetric
          const pt = K * sine / dist * 40 / N;
          ft[i] += pt; ft[j] -= pt;
        }
      }
      for (let i = 0; i < N; i++) {
        vx[i] = (vx[i] + fx[i] * s * scale) * 0.96;
        vy[i] = (vy[i] + fy[i] * s * scale) * 0.96;
        // a slow shared rotation: the ring turning
        const rx = px[i] - cx, ry = py[i] - cy, rd = Math.hypot(rx, ry) || 1;
        px[i] += (vx[i] + (-ry / rd) * spin * 60) * s;
        py[i] += (vy[i] + (rx / rd) * spin * 60) * s;
        th[i] += (om[i] + ft[i]) * s;
      }
    }

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    // every body a dim mote; its brightness on top is its phase, so the wave
    // is seen running round the ring as a chase of lights over the ring of bodies
    ctx.fillStyle = "rgba(255,251,244,1)";
    ctx.beginPath();
    for (let i = 0; i < N; i++) { ctx.moveTo(px[i] + 1.1, py[i]); ctx.arc(px[i], py[i], 1.1, 0, TAU); }
    ctx.globalAlpha = 0.2;
    ctx.fill();
    ctx.beginPath();
    for (let i = 0; i < N; i++) {
      const b = Math.pow(0.5 + 0.5 * Math.sin(th[i]), 3);
      if (b < 0.1) continue;
      const rad = 1.6 + 1.8 * b;
      ctx.moveTo(px[i] + rad, py[i]);
      ctx.arc(px[i], py[i], rad, 0, TAU);
    }
    ctx.globalAlpha = 0.85;
    ctx.fill();
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = "source-over";
  },
};
