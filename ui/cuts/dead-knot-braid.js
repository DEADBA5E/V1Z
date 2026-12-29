// dead-knot-braid — five strands being woven, over and under, down the frame.
//
// Five strands run the height of the frame and weave left and right:
//   x_i(y) = cx + A·sin(ω·y + φ_i),  φ_i = 2πi/5
// each the same wave, a fifth of a turn apart, so they cross as they descend.
// A strand's depth is the slope of its weave — a strand moving right passes
// over the one moving left — so the crossings read over/under: where a strand
// goes under, a gap opens in its thread and the other passes unbroken. The
// bass widens the weave, the mids carry the drift that makes the braid
// travel, and the beat brightens every thread; a drop spreads the strands
// wide and lets them settle. Light on nothing: the backdrop shows between
// the strands.

const TAU = Math.PI * 2;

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
  name: "dead-knot-braid",
  about: "five strands woven over and under down the frame, each crossing read by a gap in the under-strand; the bass widens the weave, a drop spreads the strands wide",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2;
    let spread = 0;
    if (d && d.age < 2 * beat) {
      const k = d.age / (2 * beat);
      spread = Math.sin(Math.PI * Math.min(1, k));
    }

    const n = 4;
    const A = w * (0.11 + 0.07 * c.low + 0.09 * spread);
    const W = 1;                          // weaves over the height
    const omega = TAU * W / h;
    const drift = t * (0.25 + 0.5 * c.mid);
    const xAt = (i, y) => cx + A * Math.sin(omega * y + TAU * i / n + drift);
    const slopeAt = (i, y) => Math.cos(omega * y + TAU * i / n + drift);   // sign -> over/under

    const M = 110;
    const xs = [];
    for (let i = 0; i < n; i++) {
      const arr = new Float64Array(M + 1);
      for (let k = 0; k <= M; k++) arr[k] = xAt(i, (k / M) * h);
      xs.push(arr);
    }

    const strike = Math.pow(1 - c.phase, 2);
    const glow = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;
    const lw = Math.max(1.2, (w / 480) * (1.6 + 1.2 * c.low));
    const strandAlpha = Math.min(1, 0.55 + 0.4 * c.full + 0.3 * glow);

    // the strands, woven
    ctx.globalCompositeOperation = "lighter";
    ctx.strokeStyle = `rgba(255,251,244,${strandAlpha})`;
    ctx.lineWidth = lw;
    for (let i = 0; i < n; i++) {
      ctx.beginPath();
      for (let k = 0; k <= M; k++) {
        const y = (k / M) * h;
        k === 0 ? ctx.moveTo(xs[i][k], y) : ctx.lineTo(xs[i][k], y);
      }
      ctx.stroke();
    }

    // crossings: where two strands swap order between samples; the right-moving
    // strand passes over, so a gap opens in the left-moving (under) strand.
    const crossings = [];
    for (let k = 0; k < M; k++) {
      const y0 = (k / M) * h, y1 = ((k + 1) / M) * h;
      for (let i = 0; i < n; i++) {
        for (let j = i + 1; j < n; j++) {
          const a0 = xs[i][k], b0 = xs[j][k], a1 = xs[i][k + 1], b1 = xs[j][k + 1];
          if ((a0 - b0) * (a1 - b1) < 0) {
            // crossed between the samples; interpolate
            const den = (a0 - b0) - (a1 - b1);
            const f = den === 0 ? 0.5 : (a0 - b0) / den;
            const yc = y0 + f * (y1 - y0);
            const xc = cx + A * Math.sin(omega * yc + TAU * i / n + drift);
            const over = slopeAt(i, yc) > 0 ? i : j;      // moving right = over
            const under = over === i ? j : i;
            crossings.push([xc, yc, under, over]);
          }
        }
      }
    }

    // gap in the under-strand (erase), then the over-strand stays unbroken
    for (const [xc, yc, under, over] of crossings) {
      const su = slopeAt(under, yc);
      const du = A * omega * su;         // dx/dy of the under strand
      const lu = Math.hypot(du, 1);
      const ux = du / lu, uy = 1 / lu;
      const gap = lw + 4;
      ctx.globalCompositeOperation = "destination-out";
      ctx.strokeStyle = "rgba(0,0,0,1)";
      ctx.lineWidth = gap;
      ctx.beginPath();
      ctx.moveTo(xc - ux * gap * 1.6, yc - uy * gap * 1.6);
      ctx.lineTo(xc + ux * gap * 1.6, yc + uy * gap * 1.6);
      ctx.stroke();

      const so = slopeAt(over, yc);
      const dox = A * omega * so;
      const lo = Math.hypot(dox, 1);
      const ox = dox / lo, oy = 1 / lo;
      ctx.globalCompositeOperation = "lighter";
      ctx.strokeStyle = `rgba(255,252,248,${strandAlpha})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      ctx.moveTo(xc - ox * gap * 1.2, yc - oy * gap * 1.2);
      ctx.lineTo(xc + ox * gap * 1.2, yc + oy * gap * 1.2);
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
