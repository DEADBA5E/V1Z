// dead-glyph-vesica — a chain of vesicae piscis marching across the frame.
//
// The first construction of the compass: two circles, each through the other's
// centre, and the almond between them — the vesica piscis, the fish-bladder,
// the womb of all proportion (its height is exactly √3 times its half-width).
// Here the compass walks on: each circle's centre is the last circle's rim, so
// the chain marches across the frame, and a second chain answers from above.
// The lows set how wide the compass opens; the chain marches faster with the
// mids; on the beat the newest vesica flashes as the compass leg comes down;
// a drop strikes a great vesica across the whole frame. Light on nothing.

const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  let lo = 0, hi = beats.length;
  while (lo < hi) { const m = (lo + hi) >> 1; if (beats[m] <= t) lo = m + 1; else hi = m; }
  const b = lo - 1;
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-glyph-vesica",
  about: "a chain of vesicae piscis marching across the frame, each circle through the last one's heart; the compass opens with the bass, the beat sets the leg down, a drop strikes one great vesica",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cy = h / 2;
    // the compass opening: the circles' radius breathes with the bass
    const rad = Math.min(w, h) * (0.16 + 0.05 * c.low);
    // the march: the chain slides left to right, its speed following the mids,
    // so the vesicae walk across the frame
    const slide = (t * (0.35 + 0.6 * c.mid) * rad) % (rad * 2);
    const strike = Math.pow(1 - c.phase, 3);
    const ink = Math.min(1, 0.40 + 0.5 * c.full);

    // two chains, one at 45% height, one at 55%, out of phase: their circles
    // cross-hatch the middle band of the frame
    for (const [rowY, phase] of [[cy - h * 0.06, 0], [cy + h * 0.06, rad]]) {
      // circles centred at x = ... -2r, 0, 2r, 4r ... offset by the march
      const off = phase - slide;
      ctx.beginPath();
      for (let x = -rad * 2 + off; x < w + rad * 2; x += rad) {
        ctx.moveTo(x + rad, rowY);
        ctx.arc(x, rowY, rad, 0, TAU);
      }
      ctx.strokeStyle = `rgba(255,248,238,${0.20 * ink})`;
      ctx.lineWidth = Math.max(0.7, rad * 0.014);
      ctx.stroke();

      // the vesicae themselves: between neighbouring centres, the almond, drawn
      // brighter as the beat strikes the compass leg down
      ctx.beginPath();
      for (let x = -rad * 2 + off; x < w + rad * 2; x += rad) {
        // the lens between this circle and the next: two 120° arcs
        ctx.moveTo(x + rad, rowY);          // start at the next centre
        ctx.arc(x, rowY, rad, -Math.PI / 3, Math.PI / 3);
        ctx.arc(x + rad, rowY, rad, Math.PI - Math.PI / 3, Math.PI + Math.PI / 3);
        ctx.closePath();
      }
      ctx.strokeStyle = `rgba(255,250,242,${(0.16 + 0.30 * strike) * ink})`;
      ctx.lineWidth = Math.max(0.8, rad * 0.02 * (1 + 0.6 * strike));
      ctx.stroke();
    }

    // a drop: one great vesica struck across the whole frame, fading over a bar
    if (d && d.age < 4 * beat) {
      const k = d.age / (4 * beat);
      const R = Math.min(w, h) * (0.55 + 0.25 * k);
      const a = 0.6 * Math.pow(1 - k, 2);
      ctx.beginPath();
      // two great circles whose centres are R apart, lens between them
      ctx.arc(cx2(w, -R / 2), cy, R, -Math.PI / 3, Math.PI / 3);
      ctx.arc(cx2(w, R / 2), cy, R, Math.PI - Math.PI / 3, Math.PI + Math.PI / 3);
      ctx.strokeStyle = `rgba(255,252,246,${a})`;
      ctx.lineWidth = Math.max(1, R * 0.01);
      ctx.stroke();
      // and the circles themselves, faint
      ctx.beginPath();
      ctx.arc(cx2(w, -R / 2), cy, R, 0, TAU);
      ctx.moveTo(cx2(w, R / 2) + R, cy);
      ctx.arc(cx2(w, R / 2), cy, R, 0, TAU);
      ctx.strokeStyle = `rgba(255,248,238,${a * 0.4})`;
      ctx.lineWidth = Math.max(0.7, R * 0.006);
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};

const cx2 = (w, dx) => w / 2 + dx;
