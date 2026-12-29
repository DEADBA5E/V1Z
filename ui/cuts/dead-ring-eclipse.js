// dead-ring-eclipse — totality over the room: a moon-shaped hole in the
// light, and round it the corona of a potential-field sun.
//
// The streamers are a tilted dipole's field lines — r = L sin²θ out from the
// limb, helmet domes over the equator, open plumes at the poles — waving
// slowly, their tips shimmering with the highs. The beat pulses the inner
// rim. A drop is the diamond ring: one brilliant point on the limb and
// Baily's beads strung round it, then the corona again. The moon itself is
// never drawn: it is the hole the music shines through.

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

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

export default {
  name: "dead-ring-eclipse",
  about: "totality: the corona as a tilted dipole's field lines round an undrawn moon; the beat pulses the rim, a drop is the diamond ring",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const R0 = Math.min(w, h) * 0.155;
    const beatLen = 60 / r.bpm;
    const d = dropInfo(r, t);
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the dipole axis tips slowly; the mids lean it further
    const tilt = 0.28 * Math.sin(TAU * t / 101) + 0.22 * (c.mid - 0.5);

    // the inner rim's pulse, an annulus of light on the beat
    const rimA = 0.10 + 0.30 * strike * (0.4 + 0.6 * c.low);
    const g = ctx.createRadialGradient(cx, cy, R0 * 0.85, cx, cy, R0 * 1.3);
    g.addColorStop(0, "rgba(255,255,250,0)");
    g.addColorStop(0.55, `rgba(255,255,250,${rimA})`);
    g.addColorStop(1, "rgba(255,255,250,0)");
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(cx, cy, R0 * 1.3, 0, TAU);
    ctx.fill();

    // a wide faint glow reaching out to where the streamers end
    const g2 = ctx.createRadialGradient(cx, cy, R0, cx, cy, R0 * 3.2);
    g2.addColorStop(0, `rgba(255,253,246,${0.045 + 0.05 * strike})`);
    g2.addColorStop(1, "rgba(255,253,246,0)");
    ctx.fillStyle = g2;
    ctx.beginPath();
    ctx.arc(cx, cy, R0 * 3.2, 0, TAU);
    ctx.fill();

    // the streamers: dipole lines r = L sin^2(theta), a dome in each hemisphere
    const ax = -Math.PI / 2 + tilt; // the axis direction (mostly up)
    const ux = Math.cos(ax), uy = Math.sin(ax);
    const vx = -uy, vy = ux;
    const NL = 7;
    for (let i = 0; i < NL; i++) {
      const L = R0 * 1.06 * Math.pow(1.38, i);
      const a0 = Math.asin(Math.sqrt(Math.min(0.98, R0 / L)));
      for (const s of [1, -1]) {
        for (let pass = 0; pass < 3; pass++) {
          ctx.strokeStyle = `rgba(255,253,248,${[0.19, 0.10, 0.055][pass]})`;
          ctx.lineWidth = [1.6, 1.0, 0.7][pass];
          ctx.beginPath();
          const SEG = 42;
          for (let k = 0; k <= SEG; k++) {
            const th = a0 + (Math.PI - 2 * a0) * (k / SEG);
            const st = Math.sin(th);
            let rr = L * st * st;
            // the slow wave along the line, and the highs' shimmer
            rr *= 1 + 0.045 * Math.sin(3 * th + i * 1.7 + t * 0.6 * s) + 0.05 * (c.high - 0.5) * Math.sin(6 * th + i + t * 2.4);
            if (rr < R0 * 1.005) rr = R0 * 1.005;
            const ct = Math.cos(th);
            const x = cx + rr * (ct * ux + s * st * vx);
            const y = cy + rr * (ct * uy + s * st * vy);
            if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
          }
          ctx.stroke();
        }
      }
    }

    // the polar plumes: short open rays brushing out from the axis ends
    ctx.strokeStyle = "rgba(255,253,248,0.09)";
    ctx.lineWidth = 0.8;
    ctx.beginPath();
    for (const s of [1, -1]) {
      for (let k = 0; k < 9; k++) {
        const spread = (k / 8 - 0.5) * 1.1 + 0.06 * Math.sin(t * 0.9 + k * 2.3 + s);
        const dx = ux * Math.cos(spread) - s * uy * Math.sin(spread);
        const dy = ux * Math.sin(spread) + s * uy * Math.cos(spread);
        const len = R0 * (0.55 + 0.45 * hash(k * 7 + s * 3 + 40));
        ctx.moveTo(cx + dx * R0 * 1.02, cy + dy * R0 * 1.02);
        ctx.lineTo(cx + dx * (R0 * 1.02 + len), cy + dy * (R0 * 1.02 + len));
      }
    }
    ctx.stroke();

    // the drop: the diamond ring and Baily's beads along the limb
    if (d && d.age < 3) {
      const fade = Math.exp(-d.age / 1.1);
      const aD = -Math.PI / 2 + tilt * 0.5 + (d.count % 2 ? 0.4 : -0.32);
      const bx = cx + R0 * 1.01 * Math.cos(aD), by = cy + R0 * 1.01 * Math.sin(aD);
      const dg = ctx.createRadialGradient(bx, by, 0, bx, by, 16);
      dg.addColorStop(0, `rgba(255,255,252,${0.9 * fade})`);
      dg.addColorStop(0.35, `rgba(255,252,240,${0.35 * fade})`);
      dg.addColorStop(1, "rgba(255,250,235,0)");
      ctx.fillStyle = dg;
      ctx.beginPath();
      ctx.arc(bx, by, 16, 0, TAU);
      ctx.fill();
      // the cross flare
      if (fade > 0.1) {
        ctx.strokeStyle = `rgba(255,255,250,${0.4 * fade})`;
        ctx.lineWidth = 0.9;
        ctx.beginPath();
        ctx.moveTo(bx - 26, by); ctx.lineTo(bx + 26, by);
        ctx.moveTo(bx, by - 26); ctx.lineTo(bx, by + 26);
        ctx.stroke();
      }
      // Baily's beads: the last valleys of the moon strung with light
      for (let k = 0; k < 7; k++) {
        const a = aD + (hash(d.count * 13 + k * 5) - 0.5) * 2.6;
        const fadeB = Math.exp(-Math.max(0, d.age - 0.12 * k) / 0.8);
        if (fadeB < 0.05) continue;
        ctx.fillStyle = `rgba(255,253,246,${0.65 * fadeB})`;
        ctx.beginPath();
        ctx.arc(cx + R0 * 1.01 * Math.cos(a), cy + R0 * 1.01 * Math.sin(a), 1.4 + 1.2 * hash(k + d.count), 0, TAU);
        ctx.fill();
      }
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
