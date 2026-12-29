// dead-flash-wavepacket — a free quantum particle's wave packet: a short train
// of oscillations wrapped in a Gaussian envelope that spreads as it travels,
// because no real particle is one clean wave. The highs set how tight the
// fringes are, the lows how fast and tall the packet rides; every beat launches
// one from the left and it disperses across the frame, a drop launches a wide
// packet full of fringes. Light on nothing, so only the packets sit over MilkDrop.

const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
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
  name: "dead-flash-wavepacket",
  about: "a quantum wave packet spreading as it travels: the highs tighten the fringes, the lows carry it; one launched each beat, a drop launches a wide packet of fringes",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;
    const baseY = h * 0.5;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    const drawOne = (t0, wide) => {
      const age = t - t0;
      const v = w * (0.30 + 0.45 * c.low);
      const life = (1.4 * w) / v;
      if (age < 0 || age > life) return;
      const xc = -w * 0.1 + v * age;
      const amp = h * 0.15 * (0.5 + 0.6 * c.low) * (wide ? 1.25 : 1);
      const lam = w * (0.02 + 0.10 * (1 - c.high));
      const k = TAU / lam;
      const s0 = w * (wide ? 0.10 : 0.05);
      const sigma = s0 * Math.sqrt(1 + (age / 0.9) ** 2);
      let fade = 1;
      if (age < 0.09) fade = age / 0.09;
      if (life - age < 0.3) fade = Math.min(fade, (life - age) / 0.3);

      const span = 3.2 * sigma, steps = 110;
      // the oscillating crest inside the envelope: the envelope shows
      // through the wiggle itself, big in the middle, gone at the edges
      const ys = [];
      for (let q = 0; q <= steps; q++) {
        const x = xc - span + (2 * span * q) / steps;
        const env = Math.exp(-((x - xc) ** 2) / (2 * sigma * sigma));
        ys.push(baseY - amp * env * Math.cos(k * (x - xc) - TAU * 2.0 * age));
      }
      ctx.beginPath();
      for (let q = 0; q <= steps; q++) {
        const x = xc - span + (2 * span * q) / steps;
        if (q === 0) ctx.moveTo(x, ys[q]); else ctx.lineTo(x, ys[q]);
      }
      ctx.strokeStyle = `rgba(255,250,240,${0.16 * fade})`;
      ctx.lineWidth = 5;
      ctx.stroke();
      ctx.strokeStyle = `rgba(255,255,252,${0.95 * fade})`;
      ctx.lineWidth = 1.5;
      ctx.stroke();
    };

    for (let b = Math.max(0, c.beat - 4); b <= c.beat; b++) drawOne(r.beats[b], false);
    if (d && d.age < beatLen) drawOne(d.t, true);

    ctx.globalCompositeOperation = "source-over";
  },
};
