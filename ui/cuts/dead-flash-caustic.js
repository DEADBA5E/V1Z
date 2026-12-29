// dead-flash-caustic — the cardioid caustic on the bottom of a coffee cup:
// light from a point on the rim reflects off the inside of the circle, and
// the reflected rays wrap a bright cusp — the envelope of the whole family.
// Here the cardioid and the rays that make it flare on every beat, and a drop
// turns the cusp white-hot. Light on nothing, so the scene shows through
// between the rays.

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
  name: "dead-flash-caustic",
  about: "the cardioid caustic of a coffee cup: the reflected rays wrap a bright cusp; each beat the rays and the curve flare, a drop turns the cusp white-hot",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;

    const cx = w * 0.5, cy = h * 0.52;
    const a = Math.min(w, h) * 0.13 * (0.9 + 0.2 * c.low);
    const hit = 0.14 + 0.86 * Math.exp(-c.phase * 1.7);
    let bloom = 0;
    if (d && d.age < beatLen) bloom = Math.exp(-d.age / (0.4 * beatLen));

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    // the cardioid: the envelope of the reflected rays
    const P = (th) => [cx + a * (2 * Math.cos(th) - Math.cos(2 * th)), cy + a * (2 * Math.sin(th) - Math.sin(2 * th))];
    ctx.beginPath();
    const S = 140;
    for (let s = 0; s <= S; s++) {
      const th = (s / S) * TAU;
      const [x, y] = P(th);
      if (s === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.closePath();
    ctx.strokeStyle = `rgba(255,250,240,${0.22 * hit + 0.10 * bloom})`;
    ctx.lineWidth = 5;
    ctx.stroke();
    ctx.strokeStyle = `rgba(255,255,250,${0.85 * hit + 0.25 * bloom})`;
    ctx.lineWidth = 1.5;
    ctx.stroke();

    // the rays whose envelope the cardioid is: tangents, densest at the cusp
    ctx.beginPath();
    const RAYS = 12;
    for (let k = 0; k < RAYS; k++) {
      const th = (k / RAYS) * TAU + t * 0.02;
      const [x, y] = P(th);
      const dx = a * (-2 * Math.sin(th) + 2 * Math.sin(2 * th));
      const dy = a * (2 * Math.cos(th) - 2 * Math.cos(2 * th));
      const m = Math.hypot(dx, dy) || 1;
      const ux = dx / m, uy = dy / m;
      const L = a * 0.85;
      ctx.moveTo(x - ux * L, y - uy * L);
      ctx.lineTo(x + ux * L, y + uy * L);
    }
    ctx.strokeStyle = `rgba(255,252,246,${0.5 * hit + 0.1 * bloom})`;
    ctx.lineWidth = 1.3;
    ctx.stroke();

    // the cusp, where the rays meet, burns brightest
    const cusp = P(0);
    ctx.fillStyle = `rgba(255,255,250,${0.9 * hit + 0.3 * bloom})`;
    ctx.beginPath();
    ctx.arc(cusp[0], cusp[1], 2.4, 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
