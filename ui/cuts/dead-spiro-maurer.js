// dead-spiro-maurer — the Maurer rose, a flower of straight chords.
//
// Peter Maurer's construction: take the rose r = sin(n·θ) and join, with a
// straight line, each point to the next one d degrees further round. The
// chords do not trace the rose — they cut across it — and out of their
// crossings falls a second, faceted rose, the curve re-built from a few dozen
// straight strokes. Here the lows pick how far each chord jumps (its angle
// step), the mids turn the whole rose, the beat brightens the chords, and
// each drop steps n to the next rose in the set. Light on nothing: only the
// straight chords sit over the scene.

const TAU = Math.PI * 2;
const DEG = Math.PI / 180;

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

// [order, angle step in degrees]; the chords jump d degrees each time
const ROSES = [[2, 29], [3, 49], [2, 24], [4, 31], [3, 61], [5, 39]];

export default {
  name: "dead-spiro-maurer",
  about: "the Maurer rose: straight chords joining points d degrees apart on a rose r=sin(nθ) build a faceted second rose; the lows pick the jump, the mids turn it, a drop steps n",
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

    const [n, dDeg] = ROSES[(drop ? drop.n + 1 : 0) % ROSES.length];
    // the lows pick how far each chord jumps, around the set's step
    const d = dDeg * (0.75 + 0.5 * c.low);
    const K = Math.max(4, Math.round(360 / d));
    const R = S * 0.86;
    const turn = t * (0.08 + 0.25 * c.mid);
    const pulse = Math.pow(1 - c.phase, 2);

    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // the chords, all in one path
    ctx.strokeStyle = `rgba(255,253,248,${0.5 + 0.3 * c.high})`;
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    for (let k = 0; k < K; k++) {
      const th0 = turn + k * d * DEG;
      const th1 = turn + ((k + 1) % K) * d * DEG;
      const r0 = Math.sin(n * th0), r1 = Math.sin(n * th1);
      ctx.moveTo(cx + R * r0 * Math.cos(th0), cy + R * r0 * Math.sin(th0));
      ctx.lineTo(cx + R * r1 * Math.cos(th1), cy + R * r1 * Math.sin(th1));
    }
    ctx.stroke();

    // the beat brightens the chords
    if (pulse > 0.01) {
      ctx.globalCompositeOperation = "lighter";
      ctx.strokeStyle = `rgba(255,255,250,${0.45 * pulse})`;
      ctx.lineWidth = 1.1;
      ctx.beginPath();
      for (let k = 0; k < K; k++) {
        const th0 = turn + k * d * DEG;
        const th1 = turn + ((k + 1) % K) * d * DEG;
        const r0 = Math.sin(n * th0), r1 = Math.sin(n * th1);
        ctx.moveTo(cx + R * r0 * Math.cos(th0), cy + R * r0 * Math.sin(th0));
        ctx.lineTo(cx + R * r1 * Math.cos(th1), cy + R * r1 * Math.sin(th1));
      }
      ctx.stroke();
      ctx.globalCompositeOperation = "source-over";
    }

    // a drop re-draws the rose with a sweep of brightness
    if (drop && drop.age < beat) {
      const p = drop.age / beat;
      ctx.globalCompositeOperation = "lighter";
      ctx.strokeStyle = `rgba(255,255,252,${0.5 * Math.pow(1 - p, 2)})`;
      ctx.lineWidth = 1.3;
      ctx.beginPath();
      for (let k = 0; k < K; k++) {
        const th0 = turn + k * d * DEG;
        const th1 = turn + ((k + 1) % K) * d * DEG;
        const r0 = Math.sin(n * th0), r1 = Math.sin(n * th1);
        ctx.moveTo(cx + R * r0 * Math.cos(th0), cy + R * r0 * Math.sin(th0));
        ctx.lineTo(cx + R * r1 * Math.cos(th1), cy + R * r1 * Math.sin(th1));
      }
      ctx.stroke();
      ctx.globalCompositeOperation = "source-over";
    }
  },
};
