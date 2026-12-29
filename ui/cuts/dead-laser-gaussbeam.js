// dead-laser-gaussbeam — a Gaussian beam brought to a waist and thrown wide.
//
// A real laser beam is not a line: it is a Gaussian, narrowest at its waist
// and spreading as 1/(zR) beyond it, the Rayleigh range the one length the
// light sets. Here the beam runs across the frame and the music plays its
// focus: the mids pull the waist tight or let it blow wide, the bass breathes
// the whole beam's power, and the highs shimmer the edge. The kick pulses a
// brighter envelope down the beam and a drop slams the focus to its tightest
// so the waist burns. Light on nothing: only the beam's envelope is drawn.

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
  name: "dead-laser-gaussbeam",
  about: "a Gaussian beam brought to a waist and thrown wide: the mids pull the focus, the bass breathes the power, the highs shimmer the edge; the drop slams the waist tight so it burns",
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

    const cy = h / 2;
    // the waist: the mids pull it tight, the drop slams it tightest
    let focus = 0.5 + 0.4 * c.mid;
    if (d && d.age < 2 * beat) focus = 1 - (1 - focus) * (d.age / (2 * beat));
    const w0 = Math.max(1.5, (2 + 22 * (1 - focus)) * (Math.min(w, h) / 540));
    // the Rayleigh range: how far from the waist the beam stays narrow
    const zR = w * (0.08 + 0.25 * focus);

    // the beam's envelope: width(z) = w0 * sqrt(1 + (z/zR)^2)
    const N = 120;
    const topPath = [], botPath = [];
    for (let k = 0; k <= N; k++) {
      const x = (k / N) * w;
      const z = x - w / 2;
      const width = w0 * Math.sqrt(1 + (z / zR) * (z / zR));
      // the highs shimmer the edge a touch
      const shimmer = 1 + c.high * 0.06 * Math.sin(k * 0.8 + t * (4 + 5 * c.high));
      const half = width * shimmer;
      topPath.push([x, cy - half]);
      botPath.push([x, cy + half]);
    }

    // the beam's glow: a soft fill between the envelopes, brightest on axis
    const ink = Math.min(1, 0.3 + 0.6 * c.low + 0.15 * strike);
    const grad = ctx.createLinearGradient(0, cy - w0 * 6, 0, cy + w0 * 6);
    grad.addColorStop(0, "rgba(255,246,232,0)");
    grad.addColorStop(0.5, `rgba(255,250,242,${0.16 * ink})`);
    grad.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.moveTo(topPath[0][0], topPath[0][1]);
    for (const [x, y] of topPath) ctx.lineTo(x, y);
    for (let k = botPath.length - 1; k >= 0; k--) ctx.lineTo(botPath[k][0], botPath[k][1]);
    ctx.closePath();
    ctx.fill();

    // the two envelope lines, bright at the waist
    for (const path of [topPath, botPath]) {
      ctx.beginPath();
      for (let k = 0; k < path.length; k++) {
        const [x, y] = path[k];
        if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      // a soft haze line under the bright core line
      ctx.strokeStyle = `rgba(255,240,224,${Math.min(1, (0.3 + 0.5 * c.low) * (0.5 + 0.5 * strike)) * 0.3})`;
      ctx.lineWidth = Math.max(1.5, 3 + 4 * strike);
      ctx.stroke();
      ctx.strokeStyle = `rgba(255,251,244,${Math.min(1, (0.35 + 0.55 * c.low) * (0.6 + 0.4 * strike))})`;
      ctx.lineWidth = Math.max(0.7, 1.2 + 2 * strike);
      ctx.stroke();
    }

    // the waist burns: a bright core where the beam is tightest
    const waistGlow = Math.min(1, 0.4 + 0.6 * focus);
    const pr = w0 * (1 + strike);
    const g = ctx.createRadialGradient(w / 2, cy, 0, w / 2, cy, pr * 9);
    g.addColorStop(0, `rgba(255,253,250,${0.5 * waistGlow + 0.4 * strike})`);
    g.addColorStop(0.3, `rgba(255,249,240,${0.3 * waistGlow})`);
    g.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(w / 2, cy, pr * 9, 0, TAU); ctx.fill();

    // the kick's pulse: a brighter envelope sweeping down the beam
    if (c.phase < 0.6) {
      const px = (c.phase / 0.6) * w;
      const pg = ctx.createLinearGradient(px - w * 0.06, 0, px + w * 0.06, 0);
      const pk = Math.pow(1 - c.phase / 0.6, 1.5);
      pg.addColorStop(0, "rgba(255,250,242,0)");
      pg.addColorStop(0.5, `rgba(255,252,248,${0.25 * pk * ink})`);
      pg.addColorStop(1, "rgba(255,250,242,0)");
      ctx.fillStyle = pg;
      ctx.fillRect(px - w * 0.06, 0, w * 0.12, h);
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
