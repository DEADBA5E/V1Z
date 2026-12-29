// dead-laser-grating — one beam split into its diffraction orders.
//
// A beam through a fine grating fans into its orders: a bright zero order and
// the rest thrown out at angles the grating's pitch sets, sin θ = mλ/d. Here
// the grating is the track's: the highs set the pitch fine so the orders fan
// wide, the mids loosen it, and the bass feeds the zero order's power. The
// orders swing as the pitch breathes, each a thin fan of light, and the kick
// blazes them all at once. A drop slides the grating and the whole fan
// slews round. Light on nothing: only the orders and their source are drawn.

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

export default {
  name: "dead-laser-grating",
  about: "one beam split into its diffraction orders: the highs set the grating fine so the orders fan wide, the bass feeds the zero order, the kick blazes them all; the drop slews the fan",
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

    // the source at the left, the grating a little way in, the orders thrown
    // from there across the frame
    const sx = w * 0.12, sy = h / 2;
    const gx = w * 0.3, gy = h / 2;

    // the grating's pitch: the highs make it fine, so the orders fan wide
    const pitch = 0.12 + 0.5 * c.high + 0.2 * c.mid;
    // the drop slides the grating and the fan slews round
    let slew = 0;
    if (d && d.age < 2 * beat) slew = 0.3 * Math.sin(Math.PI * Math.min(1, d.age / beat));

    // the incoming beam from the source to the grating
    const ink = Math.min(1, 0.4 + 0.6 * c.low);
    ctx.strokeStyle = `rgba(255,240,224,${0.25 * ink + 0.2 * strike})`;
    ctx.lineWidth = Math.max(1.5, 3 + 2 * strike);
    ctx.beginPath();
    ctx.moveTo(sx, sy);
    ctx.lineTo(gx, gy);
    ctx.stroke();
    ctx.strokeStyle = `rgba(255,251,244,${0.6 * ink + 0.3 * strike})`;
    ctx.lineWidth = Math.max(0.7, 1.2 + strike);
    ctx.beginPath();
    ctx.moveTo(sx, sy);
    ctx.lineTo(gx, gy);
    ctx.stroke();

    // the orders: m = 0, ±1, ±2, ... each at sin θ = m·pitch, the zero order
    // brightest, the rest falling as the grating's sinc envelope
    const reach = Math.hypot(w, h);
    const base = Math.atan2(h / 2 - gy, w - gx) + slew;
    const MORD = 5;
    for (let m = -MORD; m <= MORD; m++) {
      const ang = base + Math.asin(Math.max(-0.9, Math.min(0.9, m * pitch)));
      // the grating's envelope: orders dim as they leave the zero order
      const env = Math.pow(Math.abs(m) < 0.5 ? 1 : Math.sin(m * 1.1) / (m * 1.1), 2);
      const alpha = Math.min(1, (0.2 + 0.75 * env) * (0.4 + 0.6 * c.full) * (0.5 + 0.5 * strike));
      if (alpha < 0.04) continue;
      const dx = Math.cos(ang), dy = Math.sin(ang);
      // the zero order and the near orders burn brighter; each a thin fan
      const lw = Math.max(0.6, (2 - Math.abs(m) * 0.25) * (1 + 0.8 * strike));
      // the haze edge, then the bright core
      ctx.strokeStyle = `rgba(255,240,224,${alpha * 0.3})`;
      ctx.lineWidth = lw * 5;
      ctx.beginPath();
      ctx.moveTo(gx, gy);
      ctx.lineTo(gx + dx * reach, gy + dy * reach);
      ctx.stroke();
      ctx.strokeStyle = `rgba(255,251,244,${alpha})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      ctx.moveTo(gx, gy);
      ctx.lineTo(gx + dx * reach, gy + dy * reach);
      ctx.stroke();
    }

    // the grating: a bright seed where the beam splits, ringing on the kick
    const pr = Math.max(2, 3 * (1 + 1.5 * strike));
    const g = ctx.createRadialGradient(gx, gy, 0, gx, gy, pr * 8);
    g.addColorStop(0, `rgba(255,253,250,${0.6 + 0.4 * strike})`);
    g.addColorStop(0.3, `rgba(255,249,240,${0.3 + 0.3 * strike})`);
    g.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(gx, gy, pr * 8, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
