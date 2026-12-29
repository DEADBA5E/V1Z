// dead-scope-ribbon — the waveform as a ribbon: a strand of light whose two
// edges are the signal and its mirror, the whole length flowing past.
//
// The last two beats are laid left to right, the newest at the right, and the
// ribbon's thickness is the signal itself — the three bands as harmonics of
// the beat, so the ribbon waves as the spectrum shifts and the crests travel
// toward the writing edge. The far end sits a little higher and a little
// dimmer, like a ribbon laid out in perspective; a drop swells the whole
// strand.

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
  name: "dead-scope-ribbon",
  about: "the waveform as a ribbon: the last two beats laid out as a strand of light, thick where the signal is loud, its crests travelling as a drop swells it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const cy = h / 2;
    const len = 60 / r.bpm;
    const w0 = TAU / len;
    const span = len * 2;

    const wave = (u) => {
      const low = band(r, u, "low"), mid = band(r, u, "mid"), high = band(r, u, "high");
      const ph = w0 * u;
      return low * Math.sin(ph) + 0.7 * mid * Math.sin(2 * ph + 0.6) + 0.5 * high * Math.sin(4 * ph + 1.3);
    };

    const drop = lastDrop(r, t);
    const surge = drop ? Math.max(0, 1 - drop.age / len) : 0;
    const amp = h * 0.11 * (1 + 0.5 * surge);
    const tilt = 0.14;                          // the far end sits a little higher

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const N = 64;
    const full = (band(r, t, "low") + band(r, t, "mid") + band(r, t, "high")) / 3;

    // the ribbon's body: a band whose top and bottom edges are the signal and
    // its mirror, lit along its whole length and gently brighter at the edge
    for (let i = 0; i < N; i++) {
      const x0 = (i / N) * w, x1 = ((i + 1) / N) * w;
      const u0 = t - (1 - x0 / w) * span;
      const u1 = t - (1 - x1 / w) * span;
      const v0 = wave(u0) * amp, v1 = wave(u1) * amp;
      const c0 = cy + tilt * (x0 / w - 0.5) * h;
      const c1 = cy + tilt * (x1 / w - 0.5) * h;
      const near = (x0 + x1) / (2 * w);         // 0 far, 1 at the writing edge
      const alpha = (0.22 + 0.28 * near) * (0.5 + 0.5 * full);
      ctx.fillStyle = `rgba(255,250,240,${alpha.toFixed(3)})`;
      ctx.beginPath();
      ctx.moveTo(x0, c0 - v0);
      ctx.lineTo(x1, c1 - v1);
      ctx.lineTo(x1, c1 + v1);
      ctx.lineTo(x0, c0 + v0);
      ctx.closePath();
      ctx.fill();
    }

    // a bright crest along the top edge of the ribbon
    ctx.beginPath();
    for (let i = 0; i <= N; i++) {
      const x = (i / N) * w;
      const u = t - (1 - x / w) * span;
      const v = wave(u) * amp;
      const c = cy + tilt * (x / w - 0.5) * h;
      i ? ctx.lineTo(x, c - v) : ctx.moveTo(x, c - v);
    }
    ctx.strokeStyle = `rgba(255,255,252,${0.5 + 0.4 * full})`;
    ctx.lineWidth = Math.max(0.9, 1.5 + 1.7 * band(r, t, "high"));
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
