// dead-spiro-polygon — the star of a regular polygon turned on itself.
//
// A regular n-gon drawn, then drawn again turned by half its angle, gives the
// classic eight-pointed star from two squares, the twelve-pointed from two
// hexagons — the star-and-polygon rosette of Islamic ornament, built from a
// few straight sides and nothing else. Here m copies of the one polygon are
// turned by π/n through each other, and the star they weave is the crossings
// of the sides. The lights set the polygon (square to octagon), the lows lay
// more copies through it, the mids turn the whole star, the beat brightens its
// points, and a drop lays the polygon's full n-fold ring at once before it
// settles back. Light on nothing: only the sides sit over the scene.

const TAU = Math.PI * 2;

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
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastOf(r, t, kind) {
  let n = -1, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (!kind || m.kind === kind) { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

const SIDES = [4, 5, 6, 8, 7, 9]; // the polygon: square to nonagon

export default {
  name: "dead-spiro-polygon",
  about: "a regular polygon turned on itself: m copies at π/n weave the star rosette of Islamic ornament; the lights set the polygon, the lows lay more copies, a drop lays the full ring at once",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const drop = lastOf(r, t, "drop");
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) / 2;
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const n = SIDES[(drop ? drop.n + 1 : 0) % SIDES.length];
    const m = 2 + Math.round(1.5 * c.low);        // copies laid through each other
    const R = S * 0.86;
    const turn = t * (0.07 + 0.25 * c.mid);
    const pulse = Math.pow(1 - c.phase, 2);

    // the polygon's vertices, once, reused for every copy
    const vx = new Float32Array(n), vy = new Float32Array(n);
    for (let i = 0; i < n; i++) {
      vx[i] = Math.cos((i / n) * TAU);
      vy[i] = Math.sin((i / n) * TAU);
    }

    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // the star polygon {n/2} ties every vertex two along, the diagonals
    // that fill the centre with the inner star
    const starStep = 2;
    const starPath = (copies, stepRot, css, lw) => {
      ctx.strokeStyle = css;
      ctx.lineWidth = lw;
      ctx.beginPath();
      for (let s = 0; s < copies; s++) {
        const ang = turn + (s / copies) * stepRot;
        const ca = Math.cos(ang), sa = Math.sin(ang);
        for (let i = 0; i <= n; i++) {
          const j = i % n;
          const x = cx + R * (vx[j] * ca - vy[j] * sa);
          const y = cy + R * (vx[j] * sa + vy[j] * ca);
          if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
        }
        for (let i = 0; i < n; i++) {
          const j = (i + starStep) % n;
          const x = cx + R * (vx[j] * ca - vy[j] * sa);
          const y = cy + R * (vx[j] * sa + vy[j] * ca);
          ctx.moveTo(cx + R * (vx[i] * ca - vy[i] * sa), cy + R * (vx[i] * sa + vy[i] * ca));
          ctx.lineTo(x, y);
        }
      }
      ctx.stroke();
    };

    const stepRot = TAU / (2 * n);
    starPath(m, stepRot, `rgba(255,253,248,${0.32 + 0.24 * c.high})`, 1);

    // the beat brightens the star
    if (pulse > 0.01) {
      ctx.globalCompositeOperation = "lighter";
      starPath(m, stepRot, `rgba(255,255,250,${0.4 * pulse})`, 1.1);
      ctx.globalCompositeOperation = "source-over";
    }

    // a drop lays the full n-fold ring at once, then it settles
    if (drop && drop.age < 1.5 * beat) {
      const p = drop.age / (1.5 * beat);
      const full = Math.min(1, p * 1.5);
      const copies = Math.max(m, Math.round(n * full));
      ctx.globalCompositeOperation = "lighter";
      starPath(copies, stepRot, `rgba(255,255,252,${0.5 * Math.pow(1 - p, 2)})`, 1.2);
      ctx.globalCompositeOperation = "source-over";
    }
  },
};
