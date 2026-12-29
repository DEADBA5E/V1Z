// dead-bio-heartbeat — a heartbeat trace: the ECG of one cardiac cycle,
// scrolling like a monitor. The trace is the standard synthetic ECG — a sum of
// five Gaussians (the P, Q, R, S and T waves of the cardiac action potential)
// — so the sharp R-spike that lands on every beat, the small Q dip before it
// and the round T wave after it are the real shape of a heartbeat, not a
// scribble. The bass sets how tall the complex swings; a drop surges the whole
// trace. Light on nothing: only the trace and a faint baseline sit over
// MilkDrop, and the phosphor fades toward the past.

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

// the cardiac cycle as a sum of Gaussians, R at phase 0 (the beat)
function ecg(p) {
  const g = (pc, a, s) => { let d = Math.abs(p - pc); d = Math.min(d, 1 - d); return a * Math.exp(-(d * d) / (s * s)); };
  return g(0.0, 1.0, 0.028) + g(0.06, -0.24, 0.022) + g(0.93, -0.09, 0.022) + g(0.30, 0.34, 0.085) + g(0.72, 0.13, 0.055);
}

export default {
  name: "dead-bio-heartbeat",
  about: "a heartbeat trace: the real ECG shape (P, Q, R, S and T as Gaussians) scrolling past, the R-spike on every beat; the bass sets the swing, a drop surges it",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beatLen = 60 / r.bpm;
    const d = lastDrop(r, t);
    const baseY = h * 0.5;
    const amp = h * 0.30 * (0.55 + 0.6 * c.low);
    const surge = d && d.age < beatLen ? 0.7 * (1 - d.age / beatLen) : 0;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineJoin = "round";
    ctx.lineCap = "round";

    // a faint baseline
    ctx.strokeStyle = "rgba(255,255,255,0.10)";
    ctx.lineWidth = 1;
    ctx.beginPath(); ctx.moveTo(0, baseY); ctx.lineTo(w, baseY); ctx.stroke();

    // two and a half beats scroll across the screen; the past fades left
    const win = beatLen * 2.5;
    const step = Math.max(1, Math.floor(w / 900));
    ctx.beginPath();
    for (let x = 0; x <= w; x += step) {
      const tx = t - (w - x) * win / w;
      const p = ((tx / beatLen) % 1 + 1) % 1;
      const y = baseY - ecg(p) * amp * (1 + surge);
      if (x === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    const grad = ctx.createLinearGradient(0, 0, w, 0);
    grad.addColorStop(0, "rgba(255,250,240,0)");
    grad.addColorStop(0.5, "rgba(255,250,240,0.32)");
    grad.addColorStop(1, "rgba(255,255,252,0.95)");
    ctx.strokeStyle = grad;
    ctx.lineWidth = 3.6;   // the phosphor glow
    ctx.stroke();
    ctx.lineWidth = 1.3;   // the bright core
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
