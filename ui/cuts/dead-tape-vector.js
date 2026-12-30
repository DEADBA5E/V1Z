// dead-tape-vector — an X-Y vector monitor drawing Lissajous figures: the
// bass sweeps the beam side to side, the mids sweep it up and down, and the
// figure that closes is the ratio of the two, one clean curve with a phosphor
// tail. A drop blooms it into a sharper, brighter figure and lets it settle.
//
// A vector CRT steers its beam anywhere, no raster: x = A·sin(a·ωt),
// y = B·sin(b·ωt + δ). When a and b are integers the curve closes — a Lissajous
// figure — and its lobes count the ratio: 3 by 2, 5 by 4, and so on. Here the
// integer pair is picked at each phrase from the band balance and eased, so
// the figure morphs from one to the next; the amplitudes breathe with the
// bands and δ drifts with the highs. Light on nothing: only the beam and its
// fading trail.

const TAU = Math.PI * 2;
const N = 220;       // the beam's trail, in samples
const F0 = 0.42;     // the figure's base frequency: a loop every couple of seconds
const PAIRS = [[2, 1], [3, 1], [3, 2], [4, 3], [5, 3], [5, 4], [2, 3], [4, 1]];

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

let last = -1, tr = null, a = 3, b = 2, ta = 3, tb = 2, delta = 0, prLast = -999;

export default {
  name: "dead-tape-vector",
  about: "an X-Y vector monitor drawing Lissajous figures: the bass sweeps the beam one way, the mids the other, and the closing ratio is the figure; each phrase morphs it, a drop blooms it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const cx = w / 2, cy = h / 2, R = Math.min(w, h) * 0.4;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    if (!tr) tr = new Float32Array(N * 2);
    const dt0 = last < 0 || t < last || t - last > 1 ? 0 : t - last;

    // a new figure each phrase, eased so it morphs; a drop pushes to the sharpest
    const pr = c.bar < 0 ? 0 : Math.floor(c.bar / 8);
    if (pr !== prLast) {
      prLast = pr;
      [ta, tb] = PAIRS[pr % PAIRS.length];
    }
    if (d && d.age < 0.4) [ta, tb] = [5, 4];

    delta += dt0 * (0.2 + 1.2 * c.high);
    // amplitudes breathe; a drop blooms
    let bloom = d && d.age < 1.4 ? 1 + 0.5 * Math.pow(1 - d.age / 1.4, 2) : 1;
    const Ax = R * 0.8 * (0.55 + 0.45 * c.low) * bloom;
    const Ay = R * 0.8 * (0.55 + 0.45 * c.mid) * bloom;

    if (dt0 === 0) {
      a = ta; b = tb;
      for (let k = 0; k < N; k++) {
        const tt = t - (N - 1 - k) / 60;
        tr[k * 2] = cx + Ax * Math.sin(TAU * a * F0 * tt);
        tr[k * 2 + 1] = cy + Ay * Math.sin(TAU * b * F0 * tt + delta);
      }
      last = t;
    } else {
      const ease = 1 - Math.exp(-dt0 * 1.8);
      a += (ta - a) * ease;
      b += (tb - b) * ease;
      last = t;
    }

    // the beam's present position
    const x = cx + Ax * Math.sin(TAU * a * F0 * t);
    const y = cy + Ay * Math.sin(TAU * b * F0 * t + delta);

    // append the beam position: drop the oldest, shift left
    for (let k = 0; k < N - 1; k++) {
      tr[k * 2] = tr[(k + 1) * 2];
      tr[k * 2 + 1] = tr[(k + 1) * 2 + 1];
    }
    tr[(N - 1) * 2] = x;
    tr[(N - 1) * 2 + 1] = y;

    // the trail: whole curve faint, the recent part bright, the beam a point
    ctx.beginPath();
    for (let k = 0; k < N; k++) {
      if (k === 0) ctx.moveTo(tr[k * 2], tr[k * 2 + 1]);
      else ctx.lineTo(tr[k * 2], tr[k * 2 + 1]);
    }
    ctx.strokeStyle = "rgba(255,252,246,0.65)";
    ctx.lineWidth = 2.5;
    ctx.stroke();

    ctx.beginPath();
    for (let k = N - 40; k < N; k++) {
      if (k === N - 40) ctx.moveTo(tr[k * 2], tr[k * 2 + 1]);
      else ctx.lineTo(tr[k * 2], tr[k * 2 + 1]);
    }
    ctx.strokeStyle = "rgba(255,253,248,0.9)";
    ctx.lineWidth = 3;
    ctx.stroke();

    const g = ctx.createRadialGradient(x, y, 0, x, y, R * 0.12);
    g.addColorStop(0, "rgba(255,254,250,0.9)");
    g.addColorStop(1, "rgba(255,250,240,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(x, y, R * 0.12, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
