// dead-nodal-drum — the nodal lines of a vibrating drumhead, drawn as light.
//
// A circular membrane's eigenmodes are u(r,θ) = J_m(α_mn · r/R)·cos(mθ), where
// α_mn is the n-th positive zero of the Bessel function J_m. Where u is zero
// the skin does not move and the sand gathers: m diameters through the centre
// and n−1 concentric circles at r = R·α_mk/α_mn. The bass picks m (how many
// diameters), the mids n (how many rings); each bar steps m and each beat steps
// n, so the figure walks the drumhead's table of resonances in time with the
// track. The highs drift the whole figure slowly round (the orientation of the
// diameters is degenerate in a perfect skin); a drop strikes a high mode and
// holds it. Light on nothing: only the nodal threads are drawn.

const TAU = Math.PI * 2;

// the n-th positive zero of J_m, m = 0..7, n = 1..5 (Abramowitz & Stegun 9.5)
const Z = [
  [2.404826, 5.520078, 8.653728, 11.791534, 14.930918],
  [3.831706, 7.015587, 10.173468, 13.323692, 16.470630],
  [5.135622, 8.417244, 11.619841, 14.795952, 17.959819],
  [6.380162, 9.761023, 13.015201, 16.223466, 19.409415],
  [7.588342, 11.064709, 14.372537, 17.615966, 20.826933],
  [8.771484, 12.338604, 15.700174, 18.980134, 22.217800],
  [9.936110, 13.589290, 17.003820, 20.320789, 23.586084],
  [11.086370, 14.821269, 18.287583, 21.641541, 24.934928],
];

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
  return { beat: b, bar, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-nodal-drum",
  about: "a drumhead's nodal lines: m diameters and n−1 concentric Bessel rings; the bass picks m, the mids n, each bar and beat step the mode, a drop strikes a high one",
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
    const R = Math.min(w, h) * 0.44;

    // the mode: m diameters from the bass (per bar), n rings from the mids (per beat)
    let m = Math.max(0, Math.min(6, Math.round(c.low * 6)));
    let n = Math.max(1, Math.min(4, 1 + Math.round(c.mid * 3)));
    if (m === 0 && n === 1) n = 2;
    let flash = 0;
    if (d && d.age < beat * 2) {
      m = 6; n = 4;
      flash = Math.pow(1 - d.age / (beat * 2), 2);
    }

    // the highs drift the figure slowly round
    const drift = t * 0.16 * (0.4 + 0.6 * c.high);
    const alpha = Math.min(1, (0.5 + 0.5 * c.full) * (0.55 + 0.45 * strike) + 0.4 * flash);

    // the figure, batched: a faint wide pass then a bright core
    const drawFigure = (lw, a) => {
      ctx.beginPath();
      for (let k = 0; k < m; k++) {
        const th = drift + (Math.PI / m) * (k + 0.5);
        const dx = Math.cos(th) * R, dy = Math.sin(th) * R;
        ctx.moveTo(cx - dx, cy - dy); ctx.lineTo(cx + dx, cy + dy);
      }
      for (let q = 1; q < n; q++) {
        const rr = R * Z[m][q - 1] / Z[m][n - 1];
        ctx.moveTo(cx + rr, cy); ctx.arc(cx, cy, rr, 0, TAU);
      }
      ctx.strokeStyle = `rgba(255,250,240,${a})`;
      ctx.lineWidth = lw;
      ctx.lineCap = "round";
      ctx.stroke();
    };

    ctx.save();
    ctx.beginPath(); ctx.arc(cx, cy, R, 0, TAU); ctx.clip();
    drawFigure(3.4, alpha * 0.16);
    drawFigure(1.1, alpha * 0.85);
    ctx.restore();

    // the rim, bright on the beat
    ctx.strokeStyle = `rgba(255,246,232,${0.18 + 0.14 * c.full + 0.35 * flash})`;
    ctx.lineWidth = 1.4;
    ctx.beginPath(); ctx.arc(cx, cy, R, 0, TAU); ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
