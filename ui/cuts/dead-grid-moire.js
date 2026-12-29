// dead-grid-moire — two fine gratings turned against each other, their beat
// drawing the moiré fringes.
//
// Overlay two line gratings of the same pitch at a small angle φ and their
// interference is a much coarser pattern of bands: the difference wavevector
// Δk = k1 − k2, of length (2π/d)·2 sin(φ/2), beats against the fine lines.
// The moiré bands run nearly across the frame and their period d/sin φ shrinks
// as the angle opens. Here one grating stays vertical and the other is turned
// by the bass, so the fringes breathe from a few wide bands to a tight stack
// as the low end swells. The two fine grids stay faint underneath, the beat
// brightens the bands, and a drop snaps the angle wide for a beat. Light on
// nothing: only the lines and the bands are drawn.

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

const D = 16; // the grating pitch, pixels

export default {
  name: "dead-grid-moire",
  about: "two fine gratings turned against each other: the bass opens the angle and the moiré bands tighten from a few wide fringes to a stack, the kick brightens them",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);
    const strike = Math.pow(1 - c.phase, 2);
    const dropGlow = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;

    const phi = 0.08 + 0.22 * c.low + 0.30 * dropGlow;
    const cosP = Math.cos(phi), sinP = Math.sin(phi);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the two fine gratings, faint, one batched path
    ctx.beginPath();
    for (let n = 0; n <= Math.ceil(w / D); n++) { ctx.moveTo(n * D, 0); ctx.lineTo(n * D, h); }
    const m1 = Math.ceil((w * cosP + h * sinP) / D);
    for (let m = 0; m <= m1; m++) {
      const xTop = m * D / cosP;
      const xBot = (m * D - h * sinP) / cosP;
      ctx.moveTo(xTop, 0); ctx.lineTo(xBot, h);
    }
    ctx.strokeStyle = "rgba(255,248,240,0.20)";
    ctx.lineWidth = 1;
    ctx.stroke();

    // the moiré bands: crests of the beat envelope, nearly horizontal
    const slope = (1 - cosP) / sinP;
    const L = D / sinP;                 // the fringe period
    const y0 = 0, y1 = h;
    const m0 = Math.floor(-(slope * w) / L) - 1;
    const m1b = Math.ceil((h) / L) + 1;
    const pulse = 0.6 + 0.4 * strike + 0.5 * dropGlow;
    for (let m = m0; m <= m1b; m++) {
      // the crest line y = slope·x − m·L
      const yy0 = -m * L, yy1 = slope * w - m * L;
      for (const [wid, a] of [[L * 0.22, 0.14], [L * 0.10, 0.26], [1.6, 0.42 * pulse]]) {
        ctx.strokeStyle = `rgba(255,252,246,${a})`;
        ctx.lineWidth = wid;
        ctx.beginPath();
        ctx.moveTo(0, yy0);
        ctx.lineTo(w, yy1);
        ctx.stroke();
      }
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
