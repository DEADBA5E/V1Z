// dead-swarm-karman — plankton through a von Kármán vortex street, glowing
// where the water is torn.
//
// Behind anything the sea flows past, vortices peel off on alternating sides
// and fall into two staggered rows — the Kármán street, the same pattern in a
// flag's flutter and in Saturn's clouds. Here the street is an ideal lattice
// of point vortices drifting downstream, and a rain of plankton is advected
// through it: passively carried, and — as the real dinoflagellates do —
// flashing where the flow stretches them. Each particle's brightness is the
// local strain it feels. The current's speed rides the full band; the beat
// sheds a fresh pair of vortices; a drop churns the whole street into a burst
// of light. Light on nothing: only the plankton's flash.

const TAU = Math.PI * 2;
const N = 560;                 // plankton
const NV = 16;                 // live vortex pairs in the street
const GAMMA = 2600;            // vortex strength
let px, py, strain;
let vx_, vy_, vg_;             // the street's vortices: x, y, strength (signed)
let vn = 0;
let last = -1, shedBeat = -1, churnFor = -2, glow = null, frameNo = 0;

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

function makeGlow() {
  const S = 32;
  const cv = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(S, S) : Object.assign(document.createElement("canvas"), { width: S, height: S });
  const g2 = cv.getContext("2d");
  const g = g2.createRadialGradient(S / 2, S / 2, 0, S / 2, S / 2, S / 2);
  g.addColorStop(0, "rgba(255,253,247,1)");
  g.addColorStop(0.3, "rgba(255,250,240,0.35)");
  g.addColorStop(1, "rgba(255,248,236,0)");
  g2.fillStyle = g;
  g2.fillRect(0, 0, S, S);
  return cv;
}

function seed(w, h, n) {
  px = new Float32Array(N); py = new Float32Array(N); strain = new Float32Array(N);
  for (let i = 0; i < N; i++) {
    px[i] = w * hash(i * 1.3 + n); py[i] = h * hash(i * 2.9 + n * 3);
    strain[i] = 0;
  }
  vx_ = new Float32Array(NV * 2); vy_ = new Float32Array(NV * 2); vg_ = new Float32Array(NV * 2);
  vn = 0;
  // pre-lay the street: staggered rows above and below the midline
  for (let k = 0; k < 10; k++) {
    vx_[vn] = w * (k / 10); vy_[vn] = h * 0.5 - h * 0.13; vg_[vn] = GAMMA; vn++;
    vx_[vn] = w * ((k + 0.5) / 10); vy_[vn] = h * 0.5 + h * 0.13; vg_[vn] = -GAMMA; vn++;
  }
}

function shed(x, y, g) {
  // drop the oldest vortex when the street is full
  if (vn >= NV * 2) {
    vx_.copyWithin(0, 2); vy_.copyWithin(0, 2); vg_.copyWithin(0, 2);
    vn -= 2;
  }
  vx_[vn] = x; vy_[vn] = y; vg_[vn] = g; vn++;
}

// the street's velocity field at (x, y), written into out: uniform current
// plus each vortex
function field(x, y, U, out) {
  let u = U, v = 0;
  for (let k = 0; k < vn; k++) {
    const dx = x - vx_[k], dy = y - vy_[k];
    const r2 = dx * dx + dy * dy + 160;      // desingularised
    const s = vg_[k] / (TAU * r2);
    u += -dy * s; v += dx * s;
  }
  out[0] = u; out[1] = v;
}
const F1 = [0, 0], F2 = [0, 0], FA = [0, 0], FB = [0, 0];

export default {
  name: "dead-swarm-karman",
  about: "plankton advected through a von Karman vortex street, flashing where the flow stretches them: the current rides the full band, the beat sheds a fresh pair of vortices, a drop churns the street to light",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);
    const dn = d ? d.n : -1;
    if (!glow) glow = makeGlow();

    const U = 60 + 170 * c.full;             // the current rides the band
    // a cold start: run the street in, so the plankton are already threaded
    // through the vortices and carry the strain the flow has worked into them
    if (last < 0 || t < last || t - last > 2) {
      seed(w, h, dn + 1);
      for (let s = 0; s < 200; s++) {
        const dt2 = 1 / 30;
        for (let k = 0; k < vn; k++) { vx_[k] += U * 0.55 * dt2; if (vx_[k] > w + 30) vx_[k] -= w + 60; }
        for (let i = 0; i < N; i++) {
          field(px[i], py[i], U, F1);
          px[i] += F1[0] * dt2; py[i] += F1[1] * dt2;
          if (px[i] > w + 12) px[i] -= w + 24;
          if (py[i] < -12) py[i] += h + 24; else if (py[i] > h + 12) py[i] -= h + 24;
        }
      }
    }
    // the beat sheds a fresh pair of vortices at the left edge
    if (c.beat >= 0 && c.beat !== shedBeat && c.phase < 0.4) {
      shedBeat = c.beat;
      shed(-10, h * 0.5 - h * 0.13, GAMMA * (0.9 + 0.3 * c.low));
      shed(-10, h * 0.5 + h * 0.13, -GAMMA * (0.9 + 0.3 * c.low));
    }
    // a drop churns the street: every vortex strengthened, every plankton lit
    if (d && d.age < 0.15 && churnFor !== dn) {
      churnFor = dn;
      for (let k = 0; k < vn; k++) vg_[k] *= 1.9;
      for (let i = 0; i < N; i++) strain[i] = Math.min(1, strain[i] + 0.8);
    }
    const dt = Math.min(0.1, Math.max(0, t - (last < 0 ? t : last)));
    last = t;

    if (dt > 0) {
      // the street drifts downstream and its vortices decay; the ones out the
      // far side are shed
      for (let k = 0; k < vn; k++) { vx_[k] += U * 0.55 * dt; vg_[k] *= Math.exp(-0.12 * dt); }
      for (let k = vn - 1; k >= 0; k--) {
        if (vx_[k] > w + 40) {
          vn--;
          vx_[k] = vx_[vn]; vy_[k] = vy_[vn]; vg_[k] = vg_[vn];
        }
      }
      // plankton advected, strained by the local velocity gradient; the strain
      // is sampled for a quarter of the swarm each frame
      frameNo++;
      const quarter = frameNo & 3;
      for (let i = 0; i < N; i++) {
        field(px[i], py[i], U, F1);
        px[i] += F1[0] * dt; py[i] += F1[1] * dt;
        // strain: the normal strain |∂u/∂x − ∂v/∂y| sampled by differencing
        // the field — high where the flow stretches: the braids between the
        // vortices, where the plankton are torn
        if ((i & 3) === quarter) {
          field(px[i] + 7, py[i], U, FA);
          field(px[i], py[i] + 7, U, FB);
          const s = Math.abs((FA[0] - F1[0]) / 7 - (FB[1] - F1[1]) / 7) * 0.5;
          strain[i] = Math.min(1, strain[i] * Math.exp(-7.2 * dt) + s * dt * 90);
        }
        if (px[i] > w + 12) { px[i] -= w + 24; py[i] = h * hash(i * 7 + t); }
        if (py[i] < -12) py[i] += h + 24; else if (py[i] > h + 12) py[i] -= h + 24;
      }
    }

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    // the vortex cores: two staggered rows of turning glows, the street itself
    for (let k = 0; k < vn; k++) {
      const g = Math.abs(vg_[k]) / GAMMA;
      if (g < 0.1) continue;
      const rad = 26 * (0.5 + 0.5 * g);
      ctx.globalAlpha = 0.22 * Math.min(1, g);
      ctx.drawImage(glow, vx_[k] - rad, vy_[k] - rad, rad * 2, rad * 2);
    }
    // each plankton: a dim mote that flares with the strain it feels
    ctx.fillStyle = "rgba(255,251,244,1)";
    ctx.beginPath();
    for (let i = 0; i < N; i++) {
      ctx.moveTo(px[i] + 1.1, py[i]);
      ctx.arc(px[i], py[i], 1.1, 0, TAU);
    }
    ctx.globalAlpha = 0.3;
    ctx.fill();
    for (let i = 0; i < N; i++) {
      const b = strain[i];
      if (b < 0.03) continue;
      const rad = 3 + 9 * b;
      ctx.globalAlpha = Math.min(1, b * 2.6);
      ctx.drawImage(glow, px[i] - rad, py[i] - rad, rad * 2, rad * 2);
    }
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = "source-over";
  },
};
