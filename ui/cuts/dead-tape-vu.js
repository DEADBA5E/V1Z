// dead-tape-vu — a pair of VU meters, the needles moved by the moving-coil's
// own physics.
//
// A VU needle is a galvanometer: a coil on a hairspring, with mass and
// damping. It does not jump to the signal; it is driven toward it as a
// second-order system, and the standard says it must reach 99% in 300 ms
// with no more than 1.5% overshoot. That spec fixes the spring and the
// damper, and it is what you see: the needle swings, overshoots a hair, and
// settles — inertia, not a line drawn where the level is. Two meters, the
// console's left and right, read the track: the left the lows and mids, the
// right the mids and highs. The scale is the VU's own (dB, zero at two
// thirds, red zone at +3); a drop pegs both needles to the stop. Light on
// nothing: the dial's face is never drawn, only its scale, needles and glow.

const TAU = Math.PI * 2;
// The VU spec: 99% in 300 ms, ~1.5% overshoot — a damped coil, ζ≈0.8, ω0≈15.
const ZETA = 0.8, W0 = 15;
// the scale: dB from -20 (rest, far left) to +3 (pegged, far right)
const DB0 = -20, DB1 = 3;
const A0 = -Math.PI / 3, SWEEP = (2 * Math.PI) / 3; // -60° to +60°
const dBtoA = (db) => A0 + ((db - DB0) / (DB1 - DB0)) * SWEEP;
const levelToA = (lv) => {
  const db = 20 * Math.log10(0.001 + lv);
  return dBtoA(db < DB0 ? DB0 : db > DB1 ? DB1 : db);
};
const TICKS = [-20, -10, -7, -5, -3, -2, -1, 0, 1, 2, 3];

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
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// the two coils: current angle and angular velocity
let last = -1, th = [0, 0], vel = [0, 0];

export default {
  name: "dead-tape-vu",
  about: "a pair of VU meters whose needles are moved by the moving-coil's own physics (99% in 300 ms, 1.5% overshoot): left reads the lows, right the mids and highs, a drop pegs both",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const px = [w * 0.28, w * 0.72], py = h * 0.74;
    const R = Math.min(w, h) * 0.34;
    const L = R * 0.86;

    // the signals the two coils read
    const sig = [0.5 * c.low + 0.5 * c.mid, 0.5 * c.mid + 0.5 * c.high];
    // a drop pegs both needles for a moment
    const peg = d && d.age < 0.35 ? 1 : 0;
    const targets = sig.map((s) => (peg ? A0 + SWEEP : levelToA(s)));

    // integrate the coil, one step per frame, from the last frame's time
    if (last < 0 || t < last || t - last > 1) {
      th = targets.slice(); vel = [0, 0];
    } else {
      let dt = t - last;
      let steps = Math.max(1, Math.min(8, Math.round(dt * 60)));
      dt /= steps;
      for (let s = 0; s < steps; s++) {
        for (let k = 0; k < 2; k++) {
          const a = -2 * ZETA * W0 * vel[k] - W0 * W0 * (th[k] - targets[k]);
          vel[k] += a * dt;
          th[k] += vel[k] * dt;
        }
      }
    }
    last = t;

    for (let k = 0; k < 2; k++) {
      const cx = px[k], cy = py;
      // the scale arc and its ticks
      ctx.beginPath();
      ctx.arc(cx, cy, R, Math.PI + A0, Math.PI + A0 + SWEEP);
      ctx.strokeStyle = "rgba(255,251,244,0.7)";
      ctx.lineWidth = 2.5;
      ctx.stroke();
      for (const db of TICKS) {
        const a = Math.PI + dBtoA(db);
        const big = db % 5 === 0 || db === 3;
        const r0 = R - (big ? 12 : 6), r1 = R + (big ? 3 : 1);
        ctx.beginPath();
        ctx.moveTo(cx + r0 * Math.cos(a), cy + r0 * Math.sin(a));
        ctx.lineTo(cx + r1 * Math.cos(a), cy + r1 * Math.sin(a));
        ctx.strokeStyle = `rgba(255,252,246,${big ? 0.75 : 0.45})`;
        ctx.lineWidth = big ? 2 : 1.3;
        ctx.stroke();
      }
      // the red zone (+1..+3), drawn bright since hue is the droid's
      ctx.beginPath();
      ctx.arc(cx, cy, R, Math.PI + dBtoA(1), Math.PI + dBtoA(3));
      ctx.strokeStyle = "rgba(255,255,252,0.95)";
      ctx.lineWidth = 3;
      ctx.stroke();

      // the needle, its angle the coil's
      const a = Math.PI + th[k];
      const nx = cx + L * Math.cos(a), ny = cy + L * Math.sin(a);
      // counterweight tail
      ctx.beginPath();
      ctx.moveTo(cx - 0.16 * L * Math.cos(a), cy - 0.16 * L * Math.sin(a));
      ctx.lineTo(nx, ny);
      ctx.strokeStyle = `rgba(255,252,246,${0.78 + 0.22 * strike})`;
      ctx.lineWidth = Math.max(1.5, 2.8 + 1.6 * strike);
      ctx.stroke();

      // the needle's bright tip and a soft glow round the pivot
      const gr = ctx.createRadialGradient(nx, ny, 0, nx, ny, 14 * (1 + strike));
      gr.addColorStop(0, `rgba(255,254,250,${0.6 + 0.4 * strike})`);
      gr.addColorStop(1, "rgba(255,250,242,0)");
      ctx.fillStyle = gr;
      ctx.beginPath(); ctx.arc(nx, ny, 14 * (1 + strike), 0, TAU); ctx.fill();

      const pg = ctx.createRadialGradient(cx, cy, 0, cx, cy, R * 0.22);
      pg.addColorStop(0, `rgba(255,252,246,${0.22 + 0.3 * strike + 0.3 * peg})`);
      pg.addColorStop(1, "rgba(255,250,240,0)");
      ctx.fillStyle = pg;
      ctx.beginPath(); ctx.arc(cx, cy, R * 0.22, 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
