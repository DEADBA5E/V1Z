// dead-ring-einstein — a point mass between us and a wandering star: the lens
// equation splits the star in two, and the nearer the alignment, the longer
// the images stretch, until at a drop the star passes dead behind the mass
// and the two arcs close into the full Einstein ring.
//
// The lens is a point mass: images at θ± = (β ± √(β² + 4θE²))/2, their
// magnifications μ± from the same equation, the arcs' lengths and weights
// read off them honestly. The star's wander is slow and Lissajous, so the
// two images orbit the lens and wax and wane; the lows lean its range, the
// highs sharpen the glint; a drop is the conjunction. Only the arcs, the
// ring and the small true star are drawn — the lens itself gives no light
// but a small bright point where the star once was.

const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats);
  const e = r.energy, hz = e.hz;
  const at = (tt) => {
    const u = Math.max(0, Math.min(e.full.length - 1, tt * hz));
    const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
    return (arr) => arr[i] + (arr[j] - arr[i]) * f;
  };
  const nxt = b + 1 < beats.length ? beats[b + 1] : beats[b] + len;
  return { beat: b, phase: b < 0 ? 0 : Math.min(1, (t - beats[b]) / (nxt - beats[b])), bar: find(bars), low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function dropInfo(r, t) {
  let last = null, count = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { last = m; count++; } }
  return last && { t: last.t, age: t - last.t, count };
}

export default {
  name: "dead-ring-einstein",
  about: "a gravitational lens: a wandering star split into two arcs by the lens equation, closing into the full Einstein ring at each drop's conjunction",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h);
    const thetaE = S * 0.26;
    const beatLen = 60 / r.bpm;
    const barLen = beatLen * (r.beats_per_bar || 4);
    const d = dropInfo(r, t);
    const strike = Math.pow(1 - c.phase, 2);

    // the star's wander: one slow Lissajous circuit; the lows lean its range
    const a1 = TAU * t / (6 * barLen);
    const a2 = TAU * t / (17 * beatLen);
    let beta = thetaE * (0.7 + 0.4 * Math.sin(a2) + 0.10 * (c.low - 0.5));
    // a drop pulls the star across the lens: the conjunction
    if (d) {
      const notch = Math.exp(-Math.pow(d.age / (0.42 * barLen), 2));
      beta *= 1 - 0.95 * notch;
    }
    beta = Math.max(beta, thetaE * 0.04);
    const angS = a1;

    // the lens equation, exactly
    const root = Math.sqrt(beta * beta + 4 * thetaE * thetaE);
    const thPlus = (beta + root) / 2;
    const thMinus = (root - beta) / 2;
    const muPlus = 0.5 + (beta * beta + 2 * thetaE * thetaE) / (2 * beta * root);
    const muMinus = muPlus - 1;
    const muTotal = muPlus + muMinus;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the lens's own soft presence: a faint glow where the star once was
    const cg = ctx.createRadialGradient(cx, cy, 0, cx, cy, thetaE * 0.55);
    cg.addColorStop(0, `rgba(255,255,250,${0.11 + 0.06 * strike})`);
    cg.addColorStop(1, "rgba(255,255,250,0)");
    ctx.fillStyle = cg;
    ctx.beginPath();
    ctx.arc(cx, cy, thetaE * 0.55, 0, TAU);
    ctx.fill();

    // the Einstein radius, dotted and faint: the ring the arcs strain toward
    ctx.strokeStyle = "rgba(255,252,246,0.20)";
    ctx.lineWidth = 1;
    ctx.setLineDash([3, 7]);
    ctx.beginPath();
    ctx.arc(cx, cy, thetaE, 0, TAU);
    ctx.stroke();
    ctx.setLineDash([]);

    // the two images: arcs whose lengths and weights are their magnifications
    const images = [
      { rr: thPlus, mu: muPlus, a0: angS },
      { rr: thMinus, mu: muMinus, a0: angS + Math.PI },
    ];
    const glint = 0.85 + 0.3 * strike * c.high;
    ctx.lineCap = "round";
    for (const im of images) {
      const half = Math.min(Math.PI * 0.98, Math.max(0.10, im.mu * 0.30));
      const alpha = Math.min(0.9, 0.32 * Math.sqrt(Math.max(0.15, im.mu))) * glint;
      // the soft glow round the arc
      ctx.strokeStyle = `rgba(255,252,246,${alpha * 0.35})`;
      ctx.lineWidth = 6;
      ctx.beginPath();
      ctx.arc(cx, cy, im.rr, im.a0 - half, im.a0 + half);
      ctx.stroke();
      // the bright core
      ctx.strokeStyle = `rgba(255,255,252,${alpha})`;
      ctx.lineWidth = 2.2;
      ctx.beginPath();
      ctx.arc(cx, cy, im.rr, im.a0 - half, im.a0 + half);
      ctx.stroke();
      // each image's bright knot at its heart
      ctx.fillStyle = `rgba(255,255,252,${Math.min(0.95, alpha * 1.4)})`;
      ctx.beginPath();
      ctx.arc(cx + im.rr * Math.cos(im.a0), cy + im.rr * Math.sin(im.a0), 2 + 0.5 * im.mu, 0, TAU);
      ctx.fill();
    }

    // the true star, small and faint, going its own way
    const sx = cx + beta * Math.cos(angS), sy = cy + beta * Math.sin(angS);
    ctx.fillStyle = "rgba(255,255,250,0.4)";
    ctx.beginPath();
    ctx.arc(sx, sy, 2, 0, TAU);
    ctx.fill();

    // the conjunction: the ring closes and flares
    if (d) {
      const ringness = Math.exp(-Math.pow(d.age / (0.45 * barLen), 2)) * Math.min(1, (muTotal - 2) / 5);
      if (ringness > 0.02) {
        ctx.strokeStyle = `rgba(255,255,252,${0.85 * ringness})`;
        ctx.lineWidth = 3;
        ctx.beginPath();
        ctx.arc(cx, cy, thetaE, 0, TAU);
        ctx.stroke();
        const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, thetaE * 0.85);
        g.addColorStop(0, `rgba(255,255,250,${0.30 * ringness})`);
        g.addColorStop(1, "rgba(255,255,250,0)");
        ctx.fillStyle = g;
        ctx.beginPath();
        ctx.arc(cx, cy, thetaE * 0.85, 0, TAU);
        ctx.fill();
      }
    }

    // the lens itself: a small bright point where the star once was
    ctx.fillStyle = "rgba(255,255,255,0.5)";
    ctx.beginPath();
    ctx.arc(cx, cy, 2, 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
