// dead-scope-ring — the waveform bent into a ring: the signal's harmonics as
// nested circles, one lobe for the bass, two for the mids, four for the highs.
//
// Each band wraps its own harmonic around a circle of its own radius, so the
// three rings are an onion of the music's spectrum: the bass bulges the inner
// ring once, the mids make the middle an ellipse, the highs ruffle the outer
// ring into four lobes. The rings swell with their bands and the whole turns
// slowly; a drop flares them all.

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
  name: "dead-scope-ring",
  about: "the waveform as nested rings: the bass one lobe, the mids two, the highs four, each swelling with its band as the whole turns",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const len = 60 / r.bpm;
    const drop = lastDrop(r, t);
    const flare = drop ? Math.max(0, 1 - drop.age / len) : 0;

    const low = band(r, t, "low"), mid = band(r, t, "mid"), high = band(r, t, "high");
    const full = (low + mid + high) / 3;
    const turn = t * 0.08 + full * 0.4;   // the whole onion turns slowly

    const S = Math.min(w, h) * 0.46;
    const rings = [
      { amp: low, harm: 1, R: 0.30, lw: 2.4, a: 0.78 },
      { amp: mid, harm: 2, R: 0.52, lw: 1.9, a: 0.8 },
      { amp: high, harm: 4, R: 0.76, lw: 1.4, a: 0.82 },
    ];

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    for (const g of rings) {
      const depth = (0.05 + 0.09 * g.amp) * (1 + 0.4 * flare);
      const N = 240;
      ctx.beginPath();
      for (let i = 0; i <= N; i++) {
        const th = TAU * i / N;
        const rad = g.R + depth * Math.sin(g.harm * th + turn);
        const x = cx + rad * S * Math.cos(th);
        const y = cy + rad * S * Math.sin(th);
        i ? ctx.lineTo(x, y) : ctx.moveTo(x, y);
      }
      const alpha = g.a * (0.6 + 0.4 * g.amp) * (1 + 0.4 * flare);
      ctx.strokeStyle = `rgba(255,252,246,${Math.min(1, alpha)})`;
      ctx.lineWidth = Math.max(0.7, g.lw * (1 + 0.6 * g.amp));
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
