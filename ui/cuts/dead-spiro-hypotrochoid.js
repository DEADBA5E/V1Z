// dead-spiro-hypotrochoid — the Spirograph's wheel running inside its ring.
//
// A gear of radius r rolls without slipping around the inside of a fixed ring
// of radius R, and a pen fixed to the gear at distance d from its centre
// writes the hypotrochoid:
//     x = (R−r)·cos θ + d·cos((R−r)/r · θ)
//     y = (R−r)·sin θ − d·sin((R−r)/r · θ)
// With R/r a whole number k the curve closes after one roll into a flower of
// k petals. Here three pens sit on the one gear at different distances, so
// the one roll writes three nested flowers, exactly the way a Spirograph
// plate layers its pens. After each drop the gear teeth step and the next
// flower is drawn in, its pens pushed out by the bass (nearer the rim the
// petals sharpen) and its whole head turning slowly with the mids. Light on
// nothing: only the inked lines and the pen's bright tip sit over the scene.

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

// petal counts the gear teeth give (k = R/r, a whole number of petals)
const TEETH = [3, 5, 7, 4, 8, 6, 10];
const N = 720; // points around one closed roll

// one hypotrochoid flower, k petals, pen at distance d, turned by ph
function flower(k, d, ph, cx, cy, S) {
  const R = k, r = 1;
  const a = R - r, w = (R - r) / r;         // the gear's arm turns w times a roll
  const scale = (S * 0.9) / (a + d);        // fit the flower's outer reach
  const xs = new Float32Array(N), ys = new Float32Array(N);
  for (let i = 0; i < N; i++) {
    const th = ph + (i / N) * TAU;
    const x = a * Math.cos(th) + d * Math.cos(w * th);
    const y = a * Math.sin(th) - d * Math.sin(w * th);
    xs[i] = cx + x * scale;
    ys[i] = cy + y * scale;
  }
  return { xs, ys };
}

export default {
  name: "dead-spiro-hypotrochoid",
  about: "the Spirograph's wheel in its ring: three pens on one gear write nested k-petal hypotrochoids; each drop re-teeths the gear, the bass pushes the pens out, the mids turn the head",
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
    const struck = drop ? drop.t : 0;
    // the pen draws the roll over three beats, then the figure holds
    const progress = Math.min(1, (t - struck) / (3 * beat));
    const drawn = Math.max(2, Math.floor(progress * N));

    // three pens on the one gear; the bass pushes the outer pen toward the rim
    const d0 = 0.5 + 0.44 * c.low;
    const pens = [
      { d: d0, a: 0.9 },
      { d: d0 * 0.62, a: 0.55 },
      { d: d0 * 0.4, a: 0.4 },
    ];
    // the whole head turns slowly, quickened by the mids
    const turn = t * (0.10 + 0.5 * c.mid);

    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // the ghost of what is still to be drawn, and the inked line so far
    for (const pen of pens) {
      const f = flower(k, pen.d, turn, cx, cy, S);
      // faint full outline (fades as the ink catches up)
      const ghostA = pen.a * 0.16 * (1 - progress);
      if (ghostA > 0.01) {
        ctx.strokeStyle = `rgba(255,255,252,${ghostA})`;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(f.xs[0], f.ys[0]);
        for (let i = 1; i < N; i++) ctx.lineTo(f.xs[i], f.ys[i]);
        ctx.closePath();
        ctx.stroke();
      }
      // the ink laid so far, bright at the pen
      ctx.strokeStyle = `rgba(255,253,248,${pen.a * (0.35 + 0.65 * progress)})`;
      ctx.lineWidth = pen.d === d0 ? 1.6 : 1.1;
      ctx.beginPath();
      ctx.moveTo(f.xs[0], f.ys[0]);
      for (let i = 1; i <= drawn; i++) ctx.lineTo(f.xs[i], f.ys[i]);
      ctx.stroke();
    }

    // the pen's bright tip, flaring on the beat
    const tip = flower(k, d0, turn, cx, cy, S);
    const ti = Math.min(drawn, N - 1);
    const flare = 1 + 1.4 * Math.pow(1 - c.phase, 2);
    ctx.globalCompositeOperation = "lighter";
    ctx.fillStyle = `rgba(255,255,250,${0.85})`;
    ctx.beginPath();
    ctx.arc(tip.xs[ti], tip.ys[ti], 2.2 * flare, 0, TAU);
    ctx.fill();

    // a drop throws the new flower open: a ring of light blooms from the hub
    if (drop && drop.age < 1.2 * beat) {
      const p = drop.age / (1.2 * beat);
      const rad = S * 0.92 * Math.pow(p, 0.6);
      ctx.strokeStyle = `rgba(255,255,252,${0.5 * Math.pow(1 - p, 2)})`;
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.arc(cx, cy, rad, 0, TAU);
      ctx.stroke();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
