// dead-bio-fireflies — fireflies synchronising. Each firefly is a Kuramoto
// oscillator: its internal clock runs at nearly its own rate, and it is pulled
// toward the average flash of the whole field, the way a firefly times its
// blink to the ones it sees. Below a coupling strength they twinkle out of
// step; past it the field snaps into a single rhythm — the same
// synchronisation transition that fires along a riverbank in a night. The
// beat nudges their clocks to the music, the full band sets the coupling, and
// on a drop the coupling surges: the whole field flashes as one, then relaxes
// back into its scattered twinkle.

const TAU = Math.PI * 2;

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

const N = 48;
const WARM = 2;   // seconds simulated on first draw, so a picture is a live field
let TH = null, OM = null, FL = null, PX = null, PY = null, VX = null, VY = null, last = -1;

function init(w, h, seed) {
  TH = new Float32Array(N); OM = new Float32Array(N); FL = new Float32Array(N);
  PX = new Float32Array(N); PY = new Float32Array(N); VX = new Float32Array(N); VY = new Float32Array(N);
  let s = (0x9e3779b9 ^ (seed * 2654435761)) >>> 0;
  const rnd = () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
  for (let i = 0; i < N; i++) {
    TH[i] = rnd() * TAU;
    OM[i] = 1 + 0.07 * (rnd() - 0.5);          // spread of natural rates
    FL[i] = 0;
    PX[i] = w * (0.06 + 0.88 * rnd());
    PY[i] = h * (0.08 + 0.84 * rnd());
    const a = rnd() * TAU, sp = 12 + 20 * rnd();   // a slow drift, like a firefly wandering
    VX[i] = Math.cos(a) * sp; VY[i] = Math.sin(a) * sp;
  }
}

// one Kuramoto step (all-to-all mean-field coupling), dt in beats
function step(dt, K) {
  let S = 0, C = 0;
  for (let i = 0; i < N; i++) { S += Math.sin(TH[i]); C += Math.cos(TH[i]); }
  S /= N; C /= N;
  for (let i = 0; i < N; i++) {
    const pull = K * (S * Math.cos(TH[i]) - C * Math.sin(TH[i]));
    const before = TH[i];
    TH[i] += (OM[i] + pull) * dt * TAU;
    if (before < TAU && TH[i] >= TAU) { FL[i] = 1; TH[i] -= TAU; }   // it flashed
    FL[i] = Math.max(0, FL[i] - dt * 1.0);
  }
}

export default {
  name: "dead-bio-fireflies",
  about: "fireflies synchronising as Kuramoto oscillators: below a coupling they twinkle apart, past it they flash as one; the beat pulls their clocks, a drop snaps them into a single flash",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beatLen = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);
    const d = lastDrop(r, t);

    if (last < 0 || t < last || t - last > 1) {
      init(w, h, Math.round(t * 7));
      last = t - WARM;
    }
    // integrate in beats, so the music's tempo is the fireflies' clock
    let owed = (t - last) / beatLen;
    last = t;
    const dt = 1 / 40;
    // coupling below the synchronisation threshold keeps them twinkling apart;
    // a drop pushes it far past the threshold and they flash as one
    const K = 0.06 + 0.26 * c.full + (d && d.age < beatLen ? 4.0 * (1 - d.age / beatLen) : 0);
    const dsec = dt * beatLen;
    while (owed > 1e-6) {
      step(dt, K);
      for (let i = 0; i < N; i++) {
        PX[i] += VX[i] * dsec; PY[i] += VY[i] * dsec;
        if (PX[i] < w * 0.05) { PX[i] = w * 0.05; VX[i] = Math.abs(VX[i]); }
        if (PX[i] > w * 0.95) { PX[i] = w * 0.95; VX[i] = -Math.abs(VX[i]); }
        if (PY[i] < h * 0.07) { PY[i] = h * 0.07; VY[i] = Math.abs(VY[i]); }
        if (PY[i] > h * 0.93) { PY[i] = h * 0.93; VY[i] = -Math.abs(VY[i]); }
      }
      owed -= dt;
    }
    // the beat nudges every clock toward firing on the kick
    for (let i = 0; i < N; i++) TH[i] -= strike * 0.5 * Math.sin(TH[i]) * dt;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // a faint body for each, so the field reads between flashes
    ctx.fillStyle = "rgba(255,255,250,0.09)";
    ctx.beginPath();
    for (let i = 0; i < N; i++) { ctx.moveTo(PX[i] + 1.3, PY[i]); ctx.arc(PX[i], PY[i], 1.3, 0, TAU); }
    ctx.fill();

    // flashes, in brightness buckets
    const levels = [0.22, 0.45, 0.75, 1.0];
    for (let bucket = 0; bucket < 4; bucket++) {
      ctx.fillStyle = `rgba(255,255,255,${0.92 * levels[bucket]})`;
      ctx.beginPath();
      for (let i = 0; i < N; i++) {
        const f = FL[i];
        if (f <= 0.05) continue;
        const b = f < 0.3 ? 0 : f < 0.6 ? 1 : f < 0.85 ? 2 : 3;
        if (b !== bucket) continue;
        ctx.moveTo(PX[i] + 2.9, PY[i]);
        ctx.arc(PX[i], PY[i], 2.9, 0, TAU);
      }
      ctx.fill();
    }
    // a little four-point star for the brightest
    ctx.strokeStyle = "rgba(255,255,255,0.85)";
    ctx.lineWidth = 0.8;
    ctx.beginPath();
    for (let i = 0; i < N; i++) {
      if (FL[i] <= 0.6) continue;
      ctx.moveTo(PX[i] - 5.5, PY[i]); ctx.lineTo(PX[i] + 5.5, PY[i]);
      ctx.moveTo(PX[i], PY[i] - 5.5); ctx.lineTo(PX[i], PY[i] + 5.5);
    }
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
