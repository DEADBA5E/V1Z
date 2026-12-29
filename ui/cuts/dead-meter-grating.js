// dead-meter-grating — the interference pattern of a diffraction grating.
//
// Monochromatic light through N narrow slits lands on a screen as
//   I(θ) = sinc²(β) · (sin(N·α) / (N·sin α))²,  α = π·d·sinθ/λ, β = π·a·sinθ/λ
// the single-slit envelope times the N-slit interference: a row of sharp
// principal maxima under a broad bell. The cut draws that row across the
// frame as light. The music is the grating: the low band opens the slit
// spacing d (the maxima walk in and out), the high band the number of slits
// N (the maxima sharpen), the mid the slit width a (the envelope's reach).
// The beat is the flashlamp — the pattern exposes bright and dies; a drop
// overexposes the whole row for a moment. Light on nothing.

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
  return { beat: b, bar, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-meter-grating",
  about: "the N-slit interference pattern: sharp maxima under a sinc² envelope, the lows opening the slit spacing, the highs the number of slits, the beat the flashlamp, a drop overexposes",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the grating's constants from the bands
    const N = 2 + Math.round(6 * c.high);        // 2..8 slits
    const dOverA = 3 + 5 * c.low;                // slit spacing over slit width
    const reach = 0.5 + 0.5 * c.mid;             // the envelope's width on screen
    const lamp = 0.35 + 0.65 * Math.pow(1 - c.phase, 2);
    const flood = d && d.age < beatLen * 0.5 ? Math.pow(1 - d.age / (beatLen * 0.5), 2) : 0;

    const cy = h * 0.5;
    const S = Math.min(w, h);

    // sample the intensity across the screen and draw it as a vertical light
    // column per x, its height the intensity — the pattern standing up
    const STEPS = 220;
    ctx.beginPath();
    let prev = 0;
    const vals = new Float32Array(STEPS + 1);
    for (let i = 0; i <= STEPS; i++) {
      const u = (i / STEPS) * 2 - 1;             // -1..1 across the screen
      const s = u / reach;                       // sinθ, scaled
      // sinc²(β) with β = π·s
      const beta = Math.PI * s;
      const env = s === 0 ? 1 : Math.pow(Math.sin(beta) / beta, 2);
      // interference: sin(N α)/sin α with α = π·d·s
      const alpha = Math.PI * dOverA * s;
      const den = Math.sin(alpha);
      const interf = Math.abs(den) < 1e-6 ? 1 : Math.pow(Math.sin(N * alpha) / (N * den), 2);
      vals[i] = env * interf;
    }
    // a light row: the intensity as height above and below the axis
    const scale = h * 0.30;
    for (let pass = 0; pass < 2; pass++) {
      ctx.strokeStyle = pass === 0
        ? `rgba(255,246,230,${(0.10 + 0.10 * c.full) * lamp + 0.2 * flood})`
        : `rgba(255,252,246,${(0.4 + 0.3 * c.full) * lamp + 0.5 * flood})`;
      ctx.lineWidth = pass === 0 ? Math.max(2, 4.5 * (S / 540)) : Math.max(0.7, 1.3 * (S / 540));
      ctx.beginPath();
      for (let i = 0; i <= STEPS; i++) {
        const x = (i / STEPS) * w;
        const y = cy - vals[i] * scale;
        i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
      }
      ctx.stroke();
    }

    // the principal maxima as standing sparks where the pattern peaks
    ctx.fillStyle = `rgba(255,255,250,${0.5 * lamp + 0.4 * flood})`;
    for (let i = 1; i < STEPS; i++) {
      if (vals[i] > 0.5 && vals[i] >= vals[i - 1] && vals[i] >= vals[i + 1]) {
        const x = (i / STEPS) * w;
        const y = cy - vals[i] * scale;
        const g = ctx.createRadialGradient(x, y, 0, x, y, 9 * (S / 540));
        g.addColorStop(0, `rgba(255,255,252,${Math.min(1, (0.3 + 0.6 * vals[i]) * lamp + 0.5 * flood)})`);
        g.addColorStop(1, "rgba(255,250,240,0)");
        ctx.fillStyle = g;
        ctx.beginPath(); ctx.arc(x, y, 9 * (S / 540), 0, Math.PI * 2); ctx.fill();
      }
    }

    // the axis, faint
    ctx.strokeStyle = `rgba(255,246,232,${0.10 + 0.06 * c.full})`;
    ctx.lineWidth = Math.max(0.6, S / 900);
    ctx.beginPath(); ctx.moveTo(0, cy); ctx.lineTo(w, cy); ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
