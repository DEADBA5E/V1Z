// dead-swarm-baitball — a school of fish holding its ball, and the predator.
//
// The bait ball is what a school does when it is hunted: every fish swims for
// the middle of its neighbours, and the middle of a frightened school is a
// ball that turns over itself like a slow whirlpool. Here the ball drifts
// with the phrase, each fish a short stroke that flashes as it turns (the
// real flash: a sardine's flank catching the light as it wheels). The highs
// make the school skittish, the lows keep it close. The beat sends a shiver
// through the ball — the wave of flashes you see run through a school — and a
// drop is the predator's pass: a shadow sweeps through, the ball is cloven in
// two, and the halves find each other again. Light on nothing: only the fish.

const TAU = Math.PI * 2;
const N = 500;
let px, py, vx, vy, flash;
let last = -1, splitFor = -2;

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
  vx = new Float32Array(N); vy = new Float32Array(N); flash = new Float32Array(N);
  for (let i = 0; i < N; i++) {
    // born in a ball, already circling
    const a = TAU * hash(i * 1.37 + n), rr = (20 + 90 * Math.cbrt(hash(i * 2.9 + n))) ;
    px[i] = w / 2 + rr * Math.cos(a); py[i] = h / 2 + rr * Math.sin(a);
    vx[i] = -Math.sin(a) * 90; vy[i] = Math.cos(a) * 90;
    flash[i] = 0;
  }
}

export default {
  name: "dead-swarm-baitball",
  about: "a school of fish holding its ball and turning over itself; the beat runs a shiver of flank-flashes through it, a drop is the predator's pass that cleaves it in two",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);
    const dn = d ? d.n : -1;

    if (last < 0 || t < last || t - last > 2) seed(w, h, dn + 1);
    // the ball's centre drifts slowly with the phrase
    const cx = w * (0.5 + 0.2 * Math.sin(t * 0.09));
    const cy = h * (0.5 + 0.16 * Math.cos(t * 0.07));
    // the predator: on a drop, a shadow sweeps through the ball left to right
    let predX = null;
    if (d && d.age < 1.6) predX = w * (-0.1 + 1.2 * (d.age / 1.6));
    if (d && d.age < 0.1) splitFor = dn;

    const dt = Math.min(0.1, Math.max(0, t - (last < 0 ? t : last)));
    last = t;
    // skittishness on the highs, closeness on the lows
    const fear = 0.5 + 1.6 * c.high;
    const close = 2.0 + 3.2 * c.low;
    const shiver = Math.pow(1 - c.phase, 2);
    if (dt > 0) {
      for (let i = 0; i < N; i++) {
        let fx = 0, fy = 0;
        // toward the ball's middle, and round it: the whirlpool
        const dx = cx - px[i], dy = cy - py[i];
        const dist = Math.hypot(dx, dy) || 1;
        const rr = Math.min(dist, 300);
        fx += (dx / dist) * close * rr * 0.02;
        fy += (dy / dist) * close * rr * 0.02;
        fx += (-dy / dist) * 120; fy += (dx / dist) * 120;   // the turn
        // the predator: a hard flee from the shadow's x-band
        if (predX !== null) {
          const pd = px[i] - predX;
          const near = Math.max(0, 1 - Math.abs(pd) / 90);
          if (near > 0) {
            fx += Math.sign(pd || 1) * near * near * 2600 * fear;
            flash[i] = Math.max(flash[i], near);
          }
        }
        // the beat's shiver: a wave of turning that runs across the ball
        if (shiver > 0.02) {
          const wave = Math.max(0, 1 - Math.abs(px[i] - (cx - 300 + 600 * (1 - shiver))) / 120);
          flash[i] = Math.max(flash[i], wave * shiver);
          fy += wave * shiver * 300;
        }
        vx[i] += fx * dt; vy[i] += fy * dt;
        // a fish swims at its own speed
        const sp = Math.hypot(vx[i], vy[i]) || 1;
        const want = 110 + 60 * fear * (predX !== null ? 1.6 : 0.4);
        vx[i] = vx[i] / sp * want; vy[i] = vy[i] / sp * want;
        px[i] += vx[i] * dt; py[i] += vy[i] * dt;
        flash[i] = Math.max(0, flash[i] - dt * 2.2);
      }
    }

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    // the fish: one stroke along the heading, and the flash where it turns
    ctx.lineCap = "round";
    ctx.beginPath();
    for (let i = 0; i < N; i++) {
      const sp = Math.hypot(vx[i], vy[i]) || 1;
      const L = 4.2;
      const ux = vx[i] / sp, uy = vy[i] / sp;
      ctx.moveTo(px[i] - ux * L, py[i] - uy * L);
      ctx.lineTo(px[i] + ux * L, py[i] + uy * L);
    }
    ctx.strokeStyle = "rgba(255,250,242,0.4)";
    ctx.lineWidth = 1.3;
    ctx.stroke();
    // the flashes: a fish's flank catching the light as it wheels
    ctx.fillStyle = "rgba(255,253,248,1)";
    for (let i = 0; i < N; i++) {
      if (flash[i] < 0.08) continue;
      ctx.globalAlpha = Math.min(0.9, flash[i]);
      ctx.beginPath(); ctx.arc(px[i], py[i], 1.6 + 1.6 * flash[i], 0, TAU); ctx.fill();
    }
    ctx.globalAlpha = 1;
    // the predator's shadow: a soft dark sweep (drawn as absence — a dim veil)
    if (predX !== null) {
      const g = ctx.createLinearGradient(predX - 110, 0, predX + 110, 0);
      g.addColorStop(0, "rgba(0,0,0,0)");
      g.addColorStop(0.5, "rgba(0,0,0,0.55)");
      g.addColorStop(1, "rgba(0,0,0,0)");
      ctx.globalCompositeOperation = "source-over";
      ctx.fillStyle = g;
      ctx.fillRect(predX - 110, 0, 220, h);
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
