// dead-scope-lissajous — the classic Lissajous figure: two sine waves at a
// whole-number frequency ratio, one driving X and one Y, drawn as they are on
// an oscilloscope's XY mode.
//
// The fundamental is the beat, so the figure closes once a beat. The bass and
// the treble are the two amplitudes; the mids swing the phase between the axes,
// so the figure breathes from a line to its fully open loop. Every drop steps
// the frequency ratio to the next in the set, re-forming the whole figure.

const TAU = Math.PI * 2;

// coprime frequency pairs, from the simplest to the most knotted
const RATIOS = [[2, 3], [1, 2], [3, 4], [3, 5], [4, 5], [2, 5], [5, 6], [3, 2]];

function band(r, t, key) {
  const e = r.energy;
  const u = Math.max(0, Math.min(e[key].length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e[key].length - 1, i + 1), f = u - i;
  return e[key][i] + (e[key][j] - e[key][i]) * f;
}

function dropCount(r, t) {
  let n = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") n++; }
  return n;
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-scope-lissajous",
  about: "a Lissajous figure: the bass and treble as its two amplitudes, the mids swinging its phase, each drop stepping the frequency ratio to a new figure",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const len = 60 / r.bpm;                       // one beat, one period
    const [a, b] = RATIOS[dropCount(r, t) % RATIOS.length];

    const low = band(r, t, "low");
    const mid = band(r, t, "mid");
    const high = band(r, t, "high");
    const full = (low + mid + high) / 3;

    // amplitudes from the bands; the phase between the axes from the mids
    const A = 0.34 + 0.66 * low;
    const B = 0.34 + 0.66 * high;
    const delta = TAU * (0.125 + 0.25 * mid);

    // a slow precession, nudged by the full band, so it never sits still
    const turn = t * 0.05 + full * 0.35;

    const drop = lastDrop(r, t);
    const flare = drop ? Math.max(0, 1 - drop.age / len) : 0;
    const scale = Math.min(w, h) * 0.34;

    const px = (X, Y) => {
      const rx = X * Math.cos(turn) - Y * Math.sin(turn);
      const ry = X * Math.sin(turn) + Y * Math.cos(turn);
      return [cx + rx * scale, cy + ry * scale];
    };

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the figure, one full period
    const N = 360;
    ctx.beginPath();
    for (let i = 0; i <= N; i++) {
      const ph = TAU * i / N;
      const [x, y] = px(A * Math.sin(a * ph + delta), B * Math.sin(b * ph));
      i ? ctx.lineTo(x, y) : ctx.moveTo(x, y);
    }
    ctx.strokeStyle = `rgba(255,252,246,${0.5 + 0.35 * full})`;
    ctx.lineWidth = Math.max(0.8, 1.4 + 2.4 * high);
    ctx.stroke();

    // a drop re-forms the figure: one bright pass as it steps
    if (flare > 0.02) {
      ctx.beginPath();
      for (let i = 0; i <= N; i++) {
        const ph = TAU * i / N;
        const [x, y] = px(A * Math.sin(a * ph + delta), B * Math.sin(b * ph));
        i ? ctx.lineTo(x, y) : ctx.moveTo(x, y);
      }
      ctx.strokeStyle = `rgba(255,255,252,${0.75 * flare})`;
      ctx.lineWidth = Math.max(0.8, 2 + 3 * high);
      ctx.stroke();
    }

    // the writing beam, at the figure's current point
    const wt = TAU * (t / len);
    const [bx, by] = px(A * Math.sin(a * wt + delta), B * Math.sin(b * wt));
    ctx.fillStyle = `rgba(255,255,254,${0.55 + 0.45 * full})`;
    ctx.beginPath();
    ctx.arc(bx, by, Math.max(1.2, 2 + 3 * high), 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
