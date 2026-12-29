// dead-laser-lissajous — the oscilloscope figure, drawn by the music.
//
// A pair of galvo mirrors steers one beam, x on one, y on the other; when the
// two drives are harmonic the trace closes into a Lissajous figure. Here the
// two frequencies are locked to the track: the bass sets the horizontal drive,
// the mids the vertical, and the highs detune the pair so the knot slowly
// rolls through its phases. The beat re-brightens the trace and a drop flings
// the figure out wide before it settles. Light on nothing: only the trace is
// drawn, the backdrop shows through its open weave.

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

// The harmonic pairs the knot rolls through: each a clean Lissajous ratio
// (x:y). The bass picks the pair, so the figure's family follows the low end.
const RATIOS = [[1, 2], [2, 3], [3, 4], [3, 2], [4, 3], [5, 4], [4, 5], [5, 6], [3, 5], [5, 3]];

export default {
  name: "dead-laser-lissajous",
  about: "a Lissajous figure drawn by two galvos: the bass picks the harmonic ratio, the mids and highs roll its phase, the drop flings it wide",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h / 2;
    // the throw of the figure: the drop flings it wide, then it settles
    let throw_ = 1;
    if (d && d.age < 2 * beat) throw_ = 1 + 0.55 * Math.pow(1 - d.age / (2 * beat), 2);
    const A = w * 0.33 * throw_, B = h * 0.33 * throw_;

    // the ratio: the bass walks the pair through the table
    const pick = Math.min(RATIOS.length - 1, Math.floor(Math.max(0, Math.min(0.999, c.low)) * RATIOS.length));
    const [nx, ny] = RATIOS[pick];
    // a slow phase drift, sped by the highs, is what rolls the knot
    const roll = t * (0.2 + 0.8 * c.high) + c.mid * TAU;
    // a second pass offset in phase gives the knot its depth
    const N = 300;

    for (const [pass, fade] of [[0, 1], [Math.PI / 3, 0.4]]) {
      ctx.beginPath();
      for (let k = 0; k <= N; k++) {
        const u = (k / N) * TAU;
        const x = cx + A * Math.sin(nx * u + roll + pass);
        const y = cy + B * Math.sin(ny * u + roll * 0.5);
        if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      const ink = Math.min(1, 0.5 + 0.5 * c.full);
      ctx.strokeStyle = `rgba(255,251,244,${Math.min(1, (0.55 + 0.45 * strike) * ink * fade)})`;
      ctx.lineWidth = Math.max(0.9, (1.4 + 2.6 * strike) * (1 + 0.6 * c.high) * fade);
      ctx.stroke();
    }

    // the beam's bright head where the trace is now, and a soft halo
    const u0 = ((t * (1.2 + c.full)) % 1) * TAU;
    const hx = cx + A * Math.sin(nx * u0 + roll);
    const hy = cy + B * Math.sin(ny * u0 + roll * 0.5);
    const pr = Math.max(2, 4 * (1 + 0.8 * strike));
    const g = ctx.createRadialGradient(hx, hy, 0, hx, hy, pr * 7);
    g.addColorStop(0, `rgba(255,253,250,${0.7 + 0.3 * strike})`);
    g.addColorStop(0.25, `rgba(255,250,242,${0.35 + 0.3 * strike})`);
    g.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(hx, hy, pr * 7, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
