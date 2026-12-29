// dead-swarm-fireflies — a meadow of fireflies learning to flash together.
//
// Each firefly is a phase oscillator (Kuramoto): its own natural tempo, and a
// coupling that pulls it toward the swarm's mean phase. Below the coupling
// threshold they blink alone; above it the meadow locks into one pulse. The
// track is the coupling: the mids carry it up through the threshold and down,
// so synchrony condenses out of noise and melts back. The beat is a zeitgeber
// — an outside flash that tugs every phase its way — and a drop scatters
// every phase at random, so the unison has to be found again while you watch.
// Each firefly is drawn as a soft glow whose brightness is a raised cosine of
// its phase: a blink, not a sine. Light on nothing: only the flashes.

const TAU = Math.PI * 2;
const N = 280;                 // fireflies
const K0 = 0.9;                // coupling at silence (under threshold for this spread)
const K_MID = 3.4;             // what the mids add — carries it over threshold

let px, py, phase, omega;      // meadow layout and oscillator state
let last = -1, scatteredFor = -2, glow = null;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  let lo = 0, hi = beats.length;
  while (lo < hi) { const m = (lo + hi) >> 1; if (beats[m] <= t) lo = m + 1; else hi = m; }
  const b = lo - 1;
  const ph = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase: ph, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null, n = -1;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { out = m; n++; } }
  return out && { ...out, age: t - out.t, n };
}

const hash = (n) => { const x = Math.sin(n * 127.1) * 43758.5453; return x - Math.floor(x); };

function seed(w, h, n) {
  px = new Float32Array(N); py = new Float32Array(N);
  phase = new Float32Array(N); omega = new Float32Array(N);
  for (let i = 0; i < N; i++) {
    // the meadow: a loose scatter over the frame
    px[i] = w * (0.04 + 0.92 * hash(i * 1.618 + n));
    py[i] = h * (0.08 + 0.84 * Math.pow(hash(i * 2.71 + n * 3), 0.8));
    phase[i] = TAU * hash(i * 4.13 + n * 7);
    // natural tempos spread ±0.55 Hz around one flash a second
    omega[i] = TAU * (0.55 + 1.1 * (hash(i * 6.31 + n * 13) - 0.5));
  }
}

// one soft glow, drawn once and stamped per firefly
function makeGlow() {
  const S = 64;
  const cv = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(S, S) : Object.assign(document.createElement("canvas"), { width: S, height: S });
  const g2 = cv.getContext("2d");
  const g = g2.createRadialGradient(S / 2, S / 2, 0, S / 2, S / 2, S / 2);
  g.addColorStop(0, "rgba(255,253,246,1)");
  g.addColorStop(0.18, "rgba(255,250,238,0.55)");
  g.addColorStop(0.5, "rgba(255,246,230,0.13)");
  g.addColorStop(1, "rgba(255,244,224,0)");
  g2.fillStyle = g;
  g2.fillRect(0, 0, S, S);
  return cv;
}

// the swarm's mean field
function meanField() {
  let sx = 0, sy = 0;
  for (let i = 0; i < N; i++) { sx += Math.cos(phase[i]); sy += Math.sin(phase[i]); }
  return { r: Math.hypot(sx, sy) / N, psi: Math.atan2(sy, sx) };
}

export default {
  name: "dead-swarm-fireflies",
  about: "a meadow of Kuramoto fireflies: the mids carry the coupling over threshold and synchrony condenses, the beat tugs every phase its way, a drop scatters them and the unison has to be found again",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const rd = input.reading;
    const { w, h } = shape;
    const c = clock(rd, t);
    const d = lastDrop(rd, t);
    const dn = d ? d.n : -1;

    if (!glow) glow = makeGlow();
    if (last < 0 || t < last || t - last > 2) {
      seed(w, h, dn + 1);
      // a cold start is run in: a few seconds at a resting coupling, so the
      // first frame shows the synchrony the meadow has found, not the scatter
      for (let s = 0; s < 240; s++) {
        const mf = meanField();
        const dt2 = 1 / 60, K = K0 + K_MID * 0.5;
        for (let i = 0; i < N; i++) phase[i] += dt2 * (omega[i] + K * mf.r * Math.sin(mf.psi - phase[i]));
      }
    }
    if (d && d.age < 0.12 && scatteredFor !== dn) {
      // a drop throws every phase to the wind
      scatteredFor = dn;
      for (let i = 0; i < N; i++) phase[i] = TAU * hash(i * 9.17 + dn * 31);
    }

    const dt = Math.min(0.1, Math.max(0, t - (last < 0 ? t : last)));
    last = t;
    const K = K0 + K_MID * c.mid;
    const tug = Math.pow(1 - c.phase, 2) * 2.4; // the beat's zeitgeber, strongest just struck
    if (dt > 0) {
      const mf = meanField();
      for (let i = 0; i < N; i++) {
        // Kuramoto: θ̇ = ω + K·r·sin(ψ − θ), the beat pulling every phase toward zero
        phase[i] += dt * (omega[i] + K * mf.r * Math.sin(mf.psi - phase[i]) - tug * Math.sin(phase[i]));
      }
    }

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    // every firefly has a body, faint between flashes, so the meadow never
    // vanishes even in the dark half of a synced pulse
    ctx.fillStyle = "rgba(255,250,242,1)";
    ctx.beginPath();
    for (let i = 0; i < N; i++) { ctx.moveTo(px[i] + 0.9, py[i]); ctx.arc(px[i], py[i], 0.9, 0, TAU); }
    ctx.globalAlpha = 0.13;
    ctx.fill();
    for (let i = 0; i < N; i++) {
      const s = 0.5 + 0.5 * Math.sin(phase[i]);
      const b = Math.pow(s, 6);           // a sharp flash at the top of the cycle
      if (b < 0.025) continue;
      const rad = 4 + 9 * b;
      ctx.globalAlpha = Math.min(1, b * 1.05);
      ctx.drawImage(glow, px[i] - rad, py[i] - rad, rad * 2, rad * 2);
    }
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = "source-over";
  },
};
