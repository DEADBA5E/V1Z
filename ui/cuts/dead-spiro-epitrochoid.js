// dead-spiro-epitrochoid — the Spirograph's wheel running on the outside of
// its ring.
//
// A gear of radius r rolls around the outside of a fixed circle of radius R,
// and a pen at distance d from the gear's centre writes the epitrochoid:
//     x = (R+r)·cos θ − d·cos((R+r)/r · θ)
//     y = (R+r)·sin θ − d·sin((R+r)/r · θ)
// where the hypotrochoid's petals fold inward, the epitrochoid's lobes reach
// outward; push d past r and each lobe knots into a loop that crosses its
// neighbour, the pinwheel a real Spirograph makes on the outside of the ring.
// Here the mids push the pen past the rim so the star knots and un-knots, the
// lows carry the bright pen round the figure, and each drop re-teeths the gear
// and flings the lobes wide. Light on nothing: the scene shows through the
// open star.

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

const TEETH = [3, 4, 5, 2, 7, 6]; // lobes per roll, a whole number
const N = 720;

function star(k, d, ph, cx, cy, S) {
  const R = k, r = 1;
  const a = R + r, w = (R + r) / r;         // the pen's arm turns w times a roll
  const scale = (S * 0.88) / (a + d);       // the lobes' outer reach
  const xs = new Float32Array(N), ys = new Float32Array(N);
  for (let i = 0; i < N; i++) {
    const th = ph + (i / N) * TAU;
    const x = a * Math.cos(th) - d * Math.cos(w * th);
    const y = a * Math.sin(th) - d * Math.sin(w * th);
    xs[i] = cx + x * scale;
    ys[i] = cy + y * scale;
  }
  return { xs, ys };
}

// a bright arc of the closed curve around the pen, layered toward the head
function comet(ctx, xs, ys, headIdx, half, alpha, lw) {
  const n = xs.length;
  const a = (headIdx - half + n) % n;
  ctx.strokeStyle = `rgba(255,253,248,${alpha})`;
  ctx.lineWidth = lw;
  ctx.beginPath();
  ctx.moveTo(xs[a], ys[a]);
  for (let j = 1; j <= 2 * half; j++) ctx.lineTo(xs[(a + j) % n], ys[(a + j) % n]);
  ctx.stroke();
}

export default {
  name: "dead-spiro-epitrochoid",
  about: "the Spirograph's wheel outside the ring: an epitrochoid whose lobes knot into loops as the mids push the pen past the rim; the lows ride the bright pen round, each drop re-teeths the gear",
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

    const k = TEETH[(drop ? drop.n + 1 : 0) % TEETH.length];
    const d = 1.0 + 0.55 * c.mid;            // always past the rim: the lobes knot
    const turn = t * (0.10 + 0.35 * c.high); // the whole figure turns
    const penSpeed = 0.22 + 0.5 * c.low;     // turns a second the pen rides
    const head = (t * penSpeed) % 1;

    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // two pens on the one gear, the outer carrying the loop, the inner a shadow
    const pens = [
      { d, a: 0.9 },
      { d: d * 0.62, a: 0.42 },
    ];
    for (const pen of pens) {
      const f = star(k, pen.d, turn, cx, cy, S);
      ctx.strokeStyle = `rgba(255,255,252,${pen.a * 0.30})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(f.xs[0], f.ys[0]);
      for (let i = 1; i < N; i++) ctx.lineTo(f.xs[i], f.ys[i]);
      ctx.closePath();
      ctx.stroke();
    }

    // the bright pen rides round the outer figure: a short trail, then the tip
    const f = star(k, d, turn, cx, cy, S);
    const headIdx = Math.floor(head * N);
    ctx.globalCompositeOperation = "lighter";
    comet(ctx, f.xs, f.ys, headIdx, 20, 0.30, 1.3);
    comet(ctx, f.xs, f.ys, headIdx, 8, 0.55, 1.6);
    const flare = 1 + 1.3 * Math.pow(1 - c.phase, 2);
    ctx.fillStyle = "rgba(255,255,250,0.9)";
    ctx.beginPath();
    ctx.arc(f.xs[headIdx], f.ys[headIdx], 2.4 * flare, 0, TAU);
    ctx.fill();

    // a drop flings the lobes wide and blooms a ring
    if (drop && drop.age < 1.4 * beat) {
      const p = drop.age / (1.4 * beat);
      const rad = S * 0.9 * Math.pow(p, 0.5);
      ctx.strokeStyle = `rgba(255,255,252,${0.55 * Math.pow(1 - p, 2)})`;
      ctx.lineWidth = 1.4;
      ctx.beginPath();
      ctx.arc(cx, cy, rad, 0, TAU);
      ctx.stroke();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
