// dead-spiro-cassini — the ovals of Cassini, pinching through the lemniscate.
//
// Cassini's oval is the locus of points whose distances to two fixed foci,
// a apart, multiply to a constant b²:
//     r⁴ − 2a²·r²·cos(2θ) + a⁴ = b⁴
//     r² = a²·cos(2θ) ± √(b⁴ − a⁴·sin²(2θ))
// While b > a it is a single oval round both foci; at b = a it pinches into
// the lemniscate (the figure-eight, r² = 2a²·cos 2θ); past that it splits
// into two ovals, one round each focus. The whole family nests one inside the
// next, so the figure is the pinch itself. Here the bass walks b through the
// pinch — the oval breathing into the lemniscate and splitting again — the
// mids turn it, the beat pulses it, and a drop swells the whole family out to
// its widest oval before it settles back to the eight. Light on nothing: only
// the ovals sit over the scene.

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

const N = 720;

// the ovals for one (a, b), returned as polylines of flat [x,y,...]
function cassini(a, b, turn, cx, cy, scale) {
  const paths = [];
  for (const sign of [1, -1]) {
    let cur = null;
    for (let i = 0; i <= N; i++) {
      const th = (i / N) * TAU;
      const c2 = Math.cos(2 * th), s2 = Math.sin(2 * th);
      const disc = b * b * b * b - a * a * a * a * s2 * s2;
      let r2 = NaN;
      if (disc >= 0) {
        r2 = a * a * c2 + sign * Math.sqrt(disc);
        if (r2 < 0) r2 = NaN;
      }
      if (Number.isNaN(r2)) { cur = null; continue; }
      const rr = Math.sqrt(r2);
      const x = cx + rr * Math.cos(th + turn) * scale;
      const y = cy + rr * Math.sin(th + turn) * scale;
      if (!cur) { cur = [x, y]; paths.push(cur); } else { cur.push(x, y); }
    }
  }
  return paths;
}

function strokePaths(ctx, paths, css, lw) {
  ctx.strokeStyle = css;
  ctx.lineWidth = lw;
  ctx.beginPath();
  for (const p of paths) {
    ctx.moveTo(p[0], p[1]);
    for (let i = 2; i < p.length; i += 2) ctx.lineTo(p[i], p[i + 1]);
  }
  ctx.stroke();
}

export default {
  name: "dead-spiro-cassini",
  about: "the ovals of Cassini: one oval round both foci pinching into the lemniscate and splitting into two as b crosses a; the bass walks the pinch, the mids turn it, a drop swells the family wide",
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

    const a = 1;
    // the bass walks b through the pinch: quiet lows split it, loud lows the fat oval
    let b0 = 0.90 + 0.62 * c.low;
    if (drop && drop.age < 1.4 * beat) {
      // a drop swells the family wide, then it settles back
      const p = drop.age / (1.4 * beat);
      b0 = b0 + 0.55 * Math.pow(1 - p, 2);
    }
    const scale = (S * 0.92) / Math.sqrt(a * a + 1.7 * 1.7);
    const turn = t * (0.08 + 0.22 * c.mid);
    const pulse = Math.pow(1 - c.phase, 2);

    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // the nested family: two fixed outer ovals for context
    strokePaths(ctx, cassini(a, 1.6, turn, cx, cy, scale), "rgba(255,253,248,0.16)", 1);
    strokePaths(ctx, cassini(a, 1.28, turn, cx, cy, scale), "rgba(255,253,248,0.22)", 1);

    // the main curve: the oval/lemniscate that the bass pinches
    const main = cassini(a, b0, turn, cx, cy, scale);
    strokePaths(ctx, main, `rgba(255,253,248,${0.55 + 0.25 * c.high})`, 1.4);

    // the beat pulses the main curve
    if (pulse > 0.01) {
      ctx.globalCompositeOperation = "lighter";
      strokePaths(ctx, main, `rgba(255,255,250,${0.5 * pulse})`, 1.6);
      ctx.globalCompositeOperation = "source-over";
    }

    // a drop also blooms a ring where the pinch is
    if (drop && drop.age < 1.4 * beat) {
      const p = drop.age / (1.4 * beat);
      ctx.globalCompositeOperation = "lighter";
      ctx.strokeStyle = `rgba(255,255,252,${0.4 * Math.pow(1 - p, 2)})`;
      ctx.lineWidth = 1.3;
      ctx.beginPath();
      ctx.arc(cx, cy, S * 0.55 * Math.pow(p, 0.5), 0, TAU);
      ctx.stroke();
      ctx.globalCompositeOperation = "source-over";
    }
  },
};
