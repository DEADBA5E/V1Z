// dead-sky-comet — a comet crossing the sky. The nucleus wears a coma of
// scattered light; behind it two tails, a straight ion tail pushed by the solar
// wind and a wider dust tail that lags and curves along the orbit. Both point
// away from the sun. The full band sets the coma and the tails' length, the
// lows the comet's pace, and a drop is an outburst: coma and tails flare out.

const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz;
  const at = (tt) => { const u = Math.max(0, Math.min(e.full.length - 1, tt * hz)); const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i; return (a) => a[i] + (a[j] - a[i]) * f; };
  return { beat: b, phase, bar, low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-sky-comet",
  about: "a comet crossing the sky: a coma of scattered light, a straight ion tail pushed by the solar wind and a wider dust tail that lags and curves; the full band sets the tails, a drop is an outburst",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    let out = 0;
    if (d && d.age < beat) out = Math.pow(1 - d.age / beat, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the comet's slow orbit, an ellipse that keeps it on the frame
    const th = t * 0.12 + 0.5;
    const cx = w / 2 + Math.cos(th) * w * 0.28;
    const cy = h / 2 + Math.sin(th) * h * 0.2;
    // the sun sits far to the left; both tails stream away from it, to the right
    const sunX = -w * 0.4, sunY = h * 0.25;
    let ux = cx - sunX, uy = cy - sunY;
    const ul = Math.hypot(ux, uy) || 1;
    ux /= ul; uy /= ul;

    const ionLen = h * (0.5 + 0.4 * c.full) * (1 + out);
    const dustLen = h * (0.34 + 0.28 * c.full) * (1 + out);

    // the dust tail: the anti-sun line bent toward the comet's velocity
    const velx = -Math.sin(th), vely = Math.cos(th);
    const bend = 0.5 + 0.25 * c.mid;
    const ddx = ux + velx * bend, ddy = uy + vely * bend;
    const ddl = Math.hypot(ddx, ddy) || 1;
    const dx = ddx / ddl, dy = ddy / ddl;

    const tail = (px, py, len, half, a, curve) => {
      const g = ctx.createLinearGradient(cx, cy, cx + px * len, cy + py * len);
      g.addColorStop(0, `rgba(255,253,248,${a})`);
      g.addColorStop(0.5, `rgba(255,252,244,${a * 0.45})`);
      g.addColorStop(1, "rgba(255,250,240,0)");
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.moveTo(cx + py * half, cy - px * half);
      const STEPS = 8;
      for (let i = 1; i <= STEPS; i++) {
        const f = i / STEPS;
        const ang = f * curve;
        const dirx = px * Math.cos(ang) - py * Math.sin(ang);
        const diry = px * Math.sin(ang) + py * Math.cos(ang);
        ctx.lineTo(cx + dirx * len * f + (-diry) * half * (1 - f * 0.7), cy + diry * len * f + dirx * half * (1 - f * 0.7));
      }
      for (let i = STEPS; i >= 1; i--) {
        const f = i / STEPS;
        const ang = f * curve;
        const dirx = px * Math.cos(ang) - py * Math.sin(ang);
        const diry = px * Math.sin(ang) + py * Math.cos(ang);
        ctx.lineTo(cx + dirx * len * f - (-diry) * half * (1 - f * 0.7), cy + diry * len * f - dirx * half * (1 - f * 0.7));
      }
      ctx.closePath();
      ctx.fill();
    };

    // the ion tail: straight, narrow, long
    tail(ux, uy, ionLen, Math.max(1.5, w * 0.012), 0.42 + 0.22 * out, 0);
    // the dust tail: wider, shorter, curved by the orbit
    tail(dx, dy, dustLen, Math.max(3, w * 0.03), 0.42 + 0.2 * c.high, 0.9 + 0.4 * out);

    // the coma
    const comaR = Math.min(w, h) * (0.06 + 0.05 * c.full) * (1 + 0.6 * out);
    const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, comaR);
    g.addColorStop(0, `rgba(255,255,252,${0.55 + 0.2 * out})`);
    g.addColorStop(1, "rgba(255,250,240,0)");
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(cx, cy, comaR, 0, TAU);
    ctx.fill();

    // the nucleus
    ctx.fillStyle = `rgba(255,255,255,${0.85 + 0.15 * out})`;
    ctx.beginPath();
    ctx.arc(cx, cy, Math.max(1.4, w * 0.004), 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
