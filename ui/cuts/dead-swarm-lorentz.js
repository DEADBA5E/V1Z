// dead-swarm-lorentz — charged particles in a magnetic field.
//
// The Lorentz force qv×B makes a charge circle: the gyro-radius is its
// momentum over the field strength, and a weak electric field adds the E×B
// drift that carries the little circles sideways in step. A plasma of ions
// fills the room — free charges turning their own circles, fast ones sweeping
// wide lazy circles and slow ones tight quick ones, in a toroidal room so the
// swarm never thins. The bass is the field: the lows tighten every circle.
// The mids feed the drift. A drop reverses the field, and the whole swarm
// turns over to circling the other way. Light on nothing: only the ions'
// tracks, each a short dash along its motion.

const TAU = Math.PI * 2;
const N = 550;
const B0 = 1.6;                // field strength at rest (rad/s at unit q/m)
let px, py, vx, vy, qm;        // qm: charge-to-mass, ±1 with a spread
let last = -1, flipFor = -2;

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
  vx = new Float32Array(N); vy = new Float32Array(N); qm = new Float32Array(N);
  for (let i = 0; i < N; i++) {
    // a plasma: ions throughout the room, random headings, mixed signs
    px[i] = w * hash(i * 1.3 + n);
    py[i] = h * hash(i * 2.9 + n * 3);
    const sp = 40 + 180 * hash(i * 4.7 + n);
    const a = TAU * hash(i * 6.1 + n * 5);
    vx[i] = sp * Math.cos(a); vy[i] = sp * Math.sin(a);
    qm[i] = (hash(i * 8.3 + n) < 0.5 ? 1 : -1) * (0.5 + 1.5 * hash(i * 9.7 + n));
  }
  // a cold start is run in: a few seconds at a resting field, so the first
  // frame is already a swarm of developed helices, not a scatter of fresh ions
  for (let s = 0; s < 240; s++) {
    const dt = 1 / 40, B = B0;
    for (let i = 0; i < N; i++) {
      const om = qm[i] * B;
      const cs = Math.cos(om * dt), sn = Math.sin(om * dt);
      const nvx = vx[i] * cs - vy[i] * sn;
      const nvy = vx[i] * sn + vy[i] * cs;
      vx[i] = nvx; vy[i] = nvy;
      px[i] += vx[i] * dt; py[i] += vy[i] * dt;
      if (px[i] < 0) px[i] += w; else if (px[i] > w) px[i] -= w;
      if (py[i] < 0) py[i] += h; else if (py[i] > h) py[i] -= h;
    }
  }
}

export default {
  name: "dead-swarm-lorentz",
  about: "charged particles in a magnetic field: gyromotion with an ExB drift, the bass tightening every circle, a drop reversing the field",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);
    const dn = d ? d.n : -1;

    if (last < 0 || t < last || t - last > 2) seed(w, h, dn + 1);
    const flip = d ? (d.n % 2 === 0 ? 1 : -1) : 1; // each drop reverses the field
    const dt = Math.min(0.1, Math.max(0, t - (last < 0 ? t : last)));
    last = t;

    // the bass is the field strength, the mids a weak electric field downward
    const B = flip * B0 * (0.5 + 1.5 * c.low);
    const E = 140 * (c.mid - 0.3);
    const uD = B !== 0 ? E / Math.abs(B) * Math.sign(B) : 0; // the E×B drift, E/B sideways, signless of charge
    if (dt > 0) {
      for (let i = 0; i < N; i++) {
        // rotate v by qv×B (a half-kick is fine at this step), then the E×B drift
        const om = qm[i] * B;
        const cs = Math.cos(om * dt), sn = Math.sin(om * dt);
        const nvx = vx[i] * cs - vy[i] * sn;
        const nvy = vx[i] * sn + vy[i] * cs;
        vx[i] = nvx; vy[i] = nvy;
        px[i] += (vx[i] + uD) * dt; py[i] += vy[i] * dt;
        // a toroidal room: ions wrap, so the plasma never thins
        if (px[i] < 0) px[i] += w; else if (px[i] > w) px[i] -= w;
        if (py[i] < 0) py[i] += h; else if (py[i] > h) py[i] -= h;
      }
    }

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    // each ion a short dash along its motion; positive and negative differ in weight
    ctx.lineCap = "round";
    ctx.beginPath();
    for (let i = 0; i < N; i++) {
      if (px[i] < 0 || px[i] > w) continue;
      const sp = Math.hypot(vx[i], vy[i]) || 1;
      const L = 2 + 5 * Math.abs(qm[i]);
      const ux = vx[i] / sp, uy = vy[i] / sp;
      ctx.moveTo(px[i] - ux * L, py[i] - uy * L);
      ctx.lineTo(px[i] + ux * L, py[i] + uy * L);
    }
    ctx.strokeStyle = "rgba(255,251,244,0.4)";
    ctx.lineWidth = 1.2;
    ctx.stroke();
    // field markers: faint vertical threads sliding at the drift speed, so the field is seen
    const spacing = 90 - 40 * c.low;
    ctx.strokeStyle = `rgba(255,248,238,${0.05 + 0.05 * c.low})`;
    ctx.lineWidth = 1;
    ctx.beginPath();
    const off = ((t * uD * 0.5) % spacing + spacing) % spacing;
    for (let x = off; x < w; x += spacing) { ctx.moveTo(x, 0); ctx.lineTo(x, h); }
    ctx.stroke();
    ctx.globalCompositeOperation = "source-over";
  },
};
