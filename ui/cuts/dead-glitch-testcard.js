// dead-glitch-testcard — a broadcast test card losing its lock.
//
// A test pattern — frame, corner brackets, concentric circles, a spoke wheel and
// a cross — drawn as thin line work, the geometry a monitor shows before the
// programme. The whole card shears sideways with the mids and rolls with the
// lows; every beat it jitters and the circles slip, and a drop breaks the rings
// into arcs as the vertical hold lets go. Light on nothing.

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
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-glitch-testcard",
  about: "a broadcast test card losing its lock: frame, circles and spoke wheel drawn as line work, shearing and rolling with the music, a drop breaking the rings into arcs",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 3);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * 0.36;
    const inset = Math.min(w, h) * 0.05;

    // the glitch: a horizontal shear, a slow roll, a beat jitter
    const shear = 0.10 * c.mid * Math.sin(t * 0.9) * (1 + 3 * strike);
    const roll = h * 0.06 * Math.sin(t * (0.5 + 0.8 * c.low));
    const jitter = (c.full > 0.4 ? 2 * c.full : 0) * Math.sin(t * 23) * strike * 6;

    ctx.save();
    ctx.translate(jitter, roll);
    ctx.transform(1, 0, shear, 1, 0, 0);
    ctx.lineWidth = 1.3;

    // corner brackets
    ctx.strokeStyle = "rgba(255,252,246,0.42)";
    const L = inset * 1.4;
    ctx.beginPath();
    for (const [sx, sy] of [[1, 1], [1, -1], [-1, 1], [-1, -1]]) {
      const px = sx > 0 ? inset : w - inset, py = sy > 0 ? inset : h - inset;
      ctx.moveTo(px + sx * L, py);
      ctx.lineTo(px, py);
      ctx.lineTo(px, py + sy * L);
    }
    ctx.stroke();

    // the circles (drop: rings break into arcs as hold slips)
    ctx.strokeStyle = "rgba(255,255,252,0.45)";
    let breakK = 0;
    if (d && d.age < beat * 1.5) breakK = 1 - d.age / (beat * 1.5);
    const rings = [1, 0.66, 0.33];
    for (let k = 0; k < rings.length; k++) {
      const rr = R * rings[k];
      ctx.beginPath();
      if (breakK > 0.02) {
        const gap = (0.4 + 0.5 * breakK) * Math.PI;
        const a0 = k * 1.7 + t * 0.4 + breakK * 3;
        ctx.arc(cx, cy, rr, a0, a0 + Math.PI * 2 - gap);
      } else {
        ctx.arc(cx, cy, rr, 0, Math.PI * 2);
      }
      ctx.stroke();
    }

    // the spoke wheel (resolution wedges)
    ctx.strokeStyle = "rgba(255,250,244,0.28)";
    ctx.beginPath();
    for (let k = 0; k < 12; k++) {
      const a = (k / 12) * Math.PI * 2 + t * 0.06 * c.high;
      ctx.moveTo(cx, cy);
      ctx.lineTo(cx + Math.cos(a) * R, cy + Math.sin(a) * R);
    }
    ctx.stroke();

    // the cross
    ctx.strokeStyle = "rgba(255,252,246,0.40)";
    ctx.beginPath();
    ctx.moveTo(cx - R, cy); ctx.lineTo(cx + R, cy);
    ctx.moveTo(cx, cy - R); ctx.lineTo(cx, cy + R);
    ctx.stroke();

    ctx.restore();
    ctx.globalCompositeOperation = "source-over";
  },
};
