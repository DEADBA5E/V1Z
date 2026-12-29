// dead-frame-rangefinder — a viewfinder that keeps finding focus on the beat.
//
// The furniture of a coupled rangefinder camera: the bright-line frame
// corners (and the parallax-corrected inner frame, shifted toward the close
// focus position as the lens racks out), the focusing patch at the centre,
// and in it a split-image prism: a subject of masts whose upper halves the
// prism throws sideways by the focus error. Focus error here is a real
// underdamped spring: at each beat the focus ring is struck and the error
// rings down through coincidence — the masts snap into one — then the bass
// breathes it back out of focus until the next beat, alternating sides like
// a hunting lens.
//
// On the music: the low band is how far the lens was out, the beat is the
// snap through focus, the mids shift the parallax frame, and a drop locks
// focus hard: the masts align, the patch ring flares, and the brackets
// strike twice.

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
  let n = -1, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

export default {
  name: "dead-frame-rangefinder",
  about: "a rangefinder's bright frame and split-image patch: the focus error is an underdamped spring struck each beat, ringing through coincidence while the bass breathes it out again",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const mn = Math.min(w, h);
    const beatLen = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);
    ctx.lineJoin = "miter";

    // focus error: drift regrows over the beat (the bass defocuses), the
    // beat's strike rings through zero — an underdamped spring — and the
    // sign alternates each beat like a hunting lens
    const p = c.phase;
    const strike = Math.pow(1 - p, 2);
    const side = c.beat % 2 === 0 ? 1 : -1;
    let err = Math.pow(p, 1.7) - Math.exp(-7 * p) * Math.cos(2 * Math.PI * 2.5 * p);
    err *= side;
    if (d && d.age < beatLen) err *= Math.max(0, (d.age - 0.12) / (beatLen - 0.12));  // a drop locks focus
    const delta = err * mn * 0.055 * (0.35 + 0.65 * c.low);

    // the bright-line frame corners (50mm), chamfered like an engraved finder
    const ins = mn * 0.055, L = mn * 0.100, ch = L * 0.32;
    const flare = d ? Math.exp(-3.5 * d.age) : 0;
    const bracket = (x, y, sx, sy, inset) => {
      const X = sx > 0 ? x : w - x, Y = sy > 0 ? y : h - y;
      const ox = X + (sx > 0 ? 0 : 0), oy = Y;
      // an L with a 45° chamfer at the elbow
      ctx.moveTo(ox + sx * L, oy);
      ctx.lineTo(ox + sx * ch, oy);
      ctx.lineTo(ox, oy + sy * ch);
      ctx.lineTo(ox, oy + sy * L);
    };
    ctx.strokeStyle = `rgba(255,252,246,${0.48 + 0.40 * strike + 0.3 * flare})`;
    ctx.lineWidth = 2.4 + 0.8 * flare;
    ctx.lineCap = "round";
    ctx.beginPath();
    for (const sx of [1, -1]) for (const sy of [1, -1]) bracket(ins, ins, sx, sy, 0);
    ctx.stroke();
    // the drop's echo: the brackets strike twice
    if (flare > 0.03) {
      ctx.strokeStyle = `rgba(255,255,252,${0.45 * flare})`;
      ctx.lineWidth = 1.1;
      ctx.beginPath();
      const e2 = mn * 0.012 * (1 - flare);
      for (const sx of [1, -1]) for (const sy of [1, -1]) bracket(ins + e2, ins + e2, sx, sy, 0);
      ctx.stroke();
    }

    // the parallax frame (the close-focus correction), drifting with the mids
    const pins = mn * 0.105;
    const par = c.mid * mn * 0.020;
    ctx.strokeStyle = `rgba(255,248,238,${0.26 + 0.28 * strike + 0.2 * c.high})`;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (const sx of [1, -1]) for (const sy of [1, -1]) {
      const X = sx > 0 ? pins + par : w - pins - par * 0.4, Y = sy > 0 ? pins + par : h - pins;
      ctx.moveTo(X + sx * L * 0.8, Y);
      ctx.lineTo(X + sx * ch * 0.7, Y);
      ctx.lineTo(X, Y + sy * ch * 0.7);
      ctx.lineTo(X, Y + sy * L * 0.8);
    }
    ctx.stroke();

    // the focusing patch: circle, split line, and the split masts
    const cx = w / 2, cy = h / 2, pr = mn * 0.075;
    ctx.strokeStyle = `rgba(255,250,242,${0.30 + 0.5 * flare + 0.18 * strike})`;
    ctx.lineWidth = 1.1 + flare;
    ctx.beginPath(); ctx.arc(cx, cy, pr, 0, TAU); ctx.stroke();

    // the prism split line
    ctx.strokeStyle = "rgba(255,248,240,0.35)";
    ctx.lineWidth = 0.8;
    ctx.beginPath(); ctx.moveTo(cx - pr, cy); ctx.lineTo(cx + pr, cy); ctx.stroke();
    // the masts: lower half true, upper half thrown by the focus error
    const masts = [[-0.42, 0.62], [-0.05, 0.95], [0.38, 0.5]];
    for (const [fx, hh] of masts) {
      const x = cx + fx * pr * 1.6;
      const y0 = cy - pr * hh, y1 = cy + pr * hh;
      // lower half
      ctx.strokeStyle = `rgba(255,252,246,${0.55 + 0.3 * c.high})`;
      ctx.lineWidth = 1.6;
      ctx.beginPath(); ctx.moveTo(x, cy); ctx.lineTo(x, y1); ctx.stroke();
      // upper half, displaced
      const near0 = Math.abs(delta) < mn * 0.002;
      ctx.strokeStyle = near0 ? `rgba(255,255,255,0.95)` : `rgba(255,240,228,${0.5 + 0.25 * c.high})`;
      ctx.lineWidth = near0 ? 1.9 : 1.4;
      ctx.beginPath(); ctx.moveTo(x + delta, y0); ctx.lineTo(x + delta, cy); ctx.stroke();
    }

    // the frame counter: faint ticks along the right edge, one per bar
    ctx.fillStyle = `rgba(255,246,236,0.30)`;
    const bars = c.beat < 0 ? 0 : Math.floor(c.beat / 4);
    for (let k = 0; k < 16; k++) {
      const y = h * 0.28 + k * h * 0.028;
      const on = k === bars % 16;
      ctx.fillRect(w - ins * 0.55 - (on ? 7 : 4), y, on ? 7 : 4, on ? 1.6 : 1);
    }
  },
};
