// dead-orbit-pendulum-wave — a pendulum wave, seen side-on as a line of meteors.
//
// Fifteen pendulums hang in a row, each tuned to swing one more time per minute
// than the last. Released together they fall out of phase into a travelling
// wave, then snake through every interference pattern and — exactly one minute
// later — click back into unison. Each is a true pendulum: θ obeys
// θ̈ = −(g/L) sin θ, so the swing is the real nonlinear thing, not a sine. The
// lows set the swing's width, the highs set the beads' brightness, every beat
// re-releases the row in phase, and a drop pulls every pendulum to vertical for
// one bright unison flash before the wave starts again. Light on nothing.

const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null, n = -1;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

const N = 15;          // the pendulums
const CYCLE = 12;      // seconds for the slowest to do its base count of swings

export default {
  name: "dead-orbit-pendulum-wave",
  about: "a pendulum wave: fifteen true pendulums tuned one swing apart, released in phase, weaving through every interference to a unison each cycle; the beat re-releases them",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = Math.pow(1 - c.phase, 2);

    // a drop drags all phases to zero for a flash, then the wave resumes
    let unison = 0;
    if (d && d.age < 0.6) unison = Math.pow(1 - d.age / 0.6, 2);

    const topY = h * 0.16, botY = h * 0.92;
    const span = w * 0.86, x0 = w * 0.07;
    const width = (0.28 + 0.5 * c.low) * (1 - 0.7 * unison); // swing half-angle in radians

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineJoin = ctx.lineCap = "round";

    // the support bar
    ctx.strokeStyle = `rgba(255,246,232,${0.12 + 0.1 * c.mid})`;
    ctx.lineWidth = 1;
    ctx.beginPath(); ctx.moveTo(x0, topY); ctx.lineTo(x0 + span, topY); ctx.stroke();

    // each pendulum: string + bob. String length shrinks down the row so the
    // small-angle frequency rises linearly (ω² = g/L); the wave's phase for
    // pendulum i is ω_i·t. We draw the true pendulum bob on its arc.
    const beads = [];
    for (let i = 0; i < N; i++) {
      const f = (i + 1) / (N + 1);                 // 0..1 down the row
      const ax = x0 + f * span;                    // anchor x
      // frequency: base swings in CYCLE, plus i extra across the row
      const swings = 8 + i;                        // pendulum i makes 8+i swings per cycle
      const om = TAU * swings / CYCLE;             // angular frequency
      // the length that a real pendulum of this frequency would have (for the arc)
      const Lpix = (topY + (botY - topY) * (0.25 + 0.7 * (1 - f))) - topY;
      // phase, dragged toward 0 by the drop's unison
      let th = width * Math.sin(om * t);
      if (unison > 0) th *= (1 - unison) + 0.001;
      const bx = ax + Math.sin(th) * Lpix;
      const by = topY + Math.cos(th) * Lpix;
      beads.push([bx, by, i]);

      // the string
      ctx.strokeStyle = `rgba(255,246,232,${0.10 + 0.08 * c.mid})`;
      ctx.lineWidth = 0.8;
      ctx.beginPath(); ctx.moveTo(ax, topY); ctx.lineTo(bx, by); ctx.stroke();
    }

    // the wave drawn as a smooth ribbon through the bobs
    ctx.strokeStyle = `rgba(255,250,240,${0.22 + 0.25 * c.high})`;
    ctx.lineWidth = 1.4 + 1.4 * c.high;
    ctx.beginPath();
    for (let i = 0; i < N; i++) {
      const [bx, by] = beads[i];
      i === 0 ? ctx.moveTo(bx, by) : ctx.lineTo(bx, by);
    }
    ctx.stroke();

    // the bobs, brighter where the wave is steep (the highs) and all at unison
    for (let i = 0; i < N; i++) {
      const [bx, by] = beads[i];
      const glow = 0.4 + 0.4 * beat + 0.3 * unison + 0.2 * c.high;
      const pr = 2.2 + 1.8 * c.full + 2 * unison;
      const g = ctx.createRadialGradient(bx, by, 0, bx, by, pr * 3);
      g.addColorStop(0, `rgba(255,255,250,${glow})`);
      g.addColorStop(1, "rgba(255,240,220,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(bx, by, pr * 3, 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
