// dead-ring-epicycles — Fourier's circles: a chain of wheels, each riding the
// one before, and the last one's tip writing a curve no wheel alone could.
//
// The chain is the curve's own Fourier series, drawn honestly: each wheel's
// radius a coefficient, each arm turning at its harmonic's rate. The trace is
// a moving light; the beat swells the tip; a drop re-voices the chain — the
// wheels re-tune to the next voicing and the curve becomes another. The highs
// add a fine harmonic's shimmer, the mids turn the whole chain slowly.

const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats);
  const e = r.energy, hz = e.hz;
  const at = (tt) => {
    const u = Math.max(0, Math.min(e.full.length - 1, tt * hz));
    const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
    return (arr) => arr[i] + (arr[j] - arr[i]) * f;
  };
  const nxt = b + 1 < beats.length ? beats[b + 1] : beats[b] + len;
  return { beat: b, phase: b < 0 ? 0 : Math.min(1, (t - beats[b]) / (nxt - beats[b])), bar: find(bars), low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function dropInfo(r, t) {
  let last = null, count = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { last = m; count++; } }
  return last && { t: last.t, age: t - last.t, count };
}

// the voicings a drop cycles the chain through: [harmonic, radius]
const SETS = [
  [[1, 1.0], [-2, 0.32], [4, 0.11]],      // the deltoid
  [[1, 1.0], [-3, 0.25], [5, 0.12]],      // the astroid
  [[1, 1.0], [2, 0.27], [-4, 0.15]],      // the bow
  [[1, 1.0], [-5, 0.18], [7, 0.10]],      // the star
];

export default {
  name: "dead-ring-epicycles",
  about: "Fourier's circles: a chain of wheels whose tip writes the curve; the beat swells it, a drop re-voices the chain",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const beatLen = 60 / r.bpm;
    const barLen = beatLen * (r.beats_per_bar || 4);
    const d = dropInfo(r, t);
    const strike = Math.pow(1 - c.phase, 2);

    // the blend: from the last voicing to this one, over a bar after a drop
    const cur = (d ? d.count : 0) % SETS.length;
    const prev = (cur + SETS.length - 1) % SETS.length;
    let u = 1;
    if (d && d.age < barLen) {
      const v = Math.max(0, d.age / barLen);
      u = v * v * (3 - 2 * v);
    }
    const amps = new Map();
    for (const [k, a] of SETS[prev]) amps.set(k, a * (1 - u));
    for (const [k, a] of SETS[cur]) amps.set(k, (amps.get(k) || 0) + a * u);
    // the highs' fine harmonic
    amps.set(9, (amps.get(9) || 0) + 0.07 * c.high);

    const sumA = [...amps.values()].reduce((x, y) => x + y, 0);
    const S = Math.min(w, h) * 0.33 / sumA;

    // one traversal of the curve in two bars; the mids turn the whole chain
    const theta = TAU * t / (2 * barLen);
    const rot = 0.3 * Math.sin(TAU * t / 47) + 0.2 * (c.mid - 0.5);

    // the tip of the chain at a given theta
    const terms = [...amps.entries()].filter(([, a]) => a * S > 2.5).sort((x, y) => y[1] - x[1]);
    const tipAt = (th, out) => {
      let x = 0, y = 0;
      for (const [k, a] of terms) {
        const an = k * th + rot;
        x += a * S * Math.cos(an);
        y += a * S * Math.sin(an);
      }
      out[0] = cx + x; out[1] = cy + y;
    };

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the trace: the last full traversal, in six passes of fading light
    const N = 200, PASSES = 6;
    const pt = [0, 0];
    for (let q = 0; q < PASSES; q++) {
      const k0 = Math.floor((q / PASSES) * N), k1 = Math.ceil(((q + 1) / PASSES) * N);
      ctx.strokeStyle = `rgba(255,253,248,${0.05 + 0.42 * Math.pow((q + 1) / PASSES, 2)})`;
      ctx.lineWidth = (0.8 + 0.9 * ((q + 1) / PASSES)) * (1 + 0.5 * strike * c.low);
      ctx.beginPath();
      for (let k = k0; k <= k1; k++) {
        tipAt(theta - TAU + (TAU * k) / N, pt);
        if (k === k0) ctx.moveTo(pt[0], pt[1]); else ctx.lineTo(pt[0], pt[1]);
      }
      ctx.stroke();
    }

    // the chain itself: each wheel and its arm
    let zx = cx, zy = cy;
    for (let j = 0; j < terms.length; j++) {
      const [k, a] = terms[j];
      const an = k * theta + rot;
      const nx = zx + a * S * Math.cos(an), ny = zy + a * S * Math.sin(an);
      const fade = 1 - j / (terms.length + 0.5);
      // the wheel
      ctx.strokeStyle = `rgba(255,252,246,${0.16 * fade})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.arc(zx, zy, a * S, 0, TAU);
      ctx.stroke();
      // the arm
      ctx.strokeStyle = `rgba(255,255,250,${0.5 * fade})`;
      ctx.lineWidth = 1.1;
      ctx.beginPath();
      ctx.moveTo(zx, zy);
      ctx.lineTo(nx, ny);
      ctx.stroke();
      zx = nx; zy = ny;
    }

    // the tip: a light that swells on the beat
    ctx.fillStyle = `rgba(255,255,250,${0.5 + 0.45 * strike})`;
    ctx.beginPath();
    ctx.arc(zx, zy, 2.4 + 3.4 * strike * (0.4 + 0.6 * c.low), 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
