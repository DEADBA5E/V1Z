// dead-scope-phosphor — an oscilloscope's time sweep: the waveform written
// left to right, the beam at the writing edge, and a phosphor afterglow
// fading the trace behind it.
//
// The signal is the three bands as the first harmonics of the beat's
// fundamental, so one sweep a beat shows one clean, changing wave. The lows
// fatten the fundamental, the mids fill the second harmonic, the highs add
// the fourth; the afterglow is brightest just behind the beam. A drop throws
// the timebase wide for a moment and the whole trace surges.

const TAU = Math.PI * 2;

function band(r, t, key) {
  const e = r.energy;
  const u = Math.max(0, Math.min(e[key].length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e[key].length - 1, i + 1), f = u - i;
  return e[key][i] + (e[key][j] - e[key][i]) * f;
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-scope-phosphor",
  about: "an oscilloscope time sweep with a phosphor afterglow: one beat one sweep, the three bands as harmonics of the signal, a drop surging the trace",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const len = 60 / r.bpm;
    const w0 = TAU / len;

    // the signal: the three bands as harmonics of the beat's fundamental
    const wave = (u) => {
      const low = band(r, u, "low"), mid = band(r, u, "mid"), high = band(r, u, "high");
      const ph = w0 * u;
      return low * Math.sin(ph) + 0.7 * mid * Math.sin(2 * ph + 0.6) + 0.5 * high * Math.sin(4 * ph + 1.3);
    };

    const drop = lastDrop(r, t);
    const surge = drop ? Math.max(0, 1 - drop.age / len) : 0;
    const sweep = len * (1 - 0.5 * surge);            // a drop shortens the timebase
    const ph = (t / sweep) % 1;                       // where the beam is, 0..1
    const cy = h / 2;
    const amp = h * 0.34 * (1 + 0.5 * surge);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the graticule: a faint scope grid
    ctx.strokeStyle = "rgba(255,255,250,0.11)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let gx = 0; gx <= 10; gx++) { ctx.moveTo(gx * w / 10, 0); ctx.lineTo(gx * w / 10, h); }
    for (let gy = 0; gy <= 6; gy++) { ctx.moveTo(0, gy * h / 6); ctx.lineTo(w, gy * h / 6); }
    ctx.stroke();
    ctx.strokeStyle = "rgba(255,255,250,0.18)";
    ctx.beginPath();
    ctx.moveTo(0, cy); ctx.lineTo(w, cy);
    ctx.stroke();

    // the trace, the afterglow fading from the beam back to the sweep start
    const N = 120;
    const high = band(r, t, "high");
    let [x0, y0] = [ph * w, cy - wave(t) * amp];
    for (let i = 1; i <= N; i++) {
      const k = i / N;                    // 0 at the beam, 1 at the sweep start
      const u = t - k * sweep;
      const x = (ph - k + 1) % 1 * w;
      const y = cy - wave(u) * amp;
      const glow = Math.pow(1 - k, 0.8);   // phosphor decay
      const alpha = glow * (0.5 + 0.4 * band(r, u, "low")) + 0.05;
      ctx.strokeStyle = `rgba(255,252,244,${Math.min(1, alpha)})`;
      ctx.lineWidth = Math.max(0.8, 1.5 + 2.0 * high * (1 - k));
      ctx.beginPath();
      ctx.moveTo(x0, y0);
      ctx.lineTo(x, y);
      ctx.stroke();
      x0 = x; y0 = y;
    }

    // the beam at the writing edge
    const bx = ph * w, by = cy - wave(t) * amp;
    ctx.fillStyle = `rgba(255,255,254,${0.6 + 0.4 * surge})`;
    ctx.beginPath();
    ctx.arc(bx, by, Math.max(1.4, 2 + 2.5 * high + 2 * surge), 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
