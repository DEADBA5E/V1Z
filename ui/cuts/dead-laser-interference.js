// dead-laser-interference — two coherent sources and the fringes where they meet.
//
// Two coherent beams thrown wide overlap, and where their wavefronts cross the
// light folds into hyperbolic fringes, the two-source interference pattern:
// the fringes sit where the path difference is a whole number of wavelengths.
// Here the two sources sit left and right and the wavelength is the music's:
// the highs squeeze the fringes fine, the mids let them breathe, and the bass
// slides the sources apart so the whole moiré fans open and shut. The kick
// sends a bright wavefront out from each source; a drop snaps the sources
// wide and the fringes flare. Light on nothing: only the fringes are drawn.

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
  name: "dead-laser-interference",
  about: "two coherent point sources and their hyperbolic fringes: the highs squeeze the pattern, the bass slides the sources, the kick fires a wavefront from each; the drop snaps them wide",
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
    // the sources slide apart with the bass; the drop snaps them wide
    let sep = 0.2 + 0.18 * c.low;
    if (d && d.age < 2 * beat) sep += 0.2 * Math.pow(1 - d.age / (2 * beat), 2);
    const s1x = w * (0.5 - sep / 2), s2x = w * (0.5 + sep / 2);

    // the wavelength: the highs squeeze it fine, the mids open it up. Kept
    // well above the cell size so the fringes read as clean bands.
    const lambda = Math.max(w, h) * (0.02 + 0.05 * (1 - c.high) + 0.03 * c.mid);
    const phase = t * (1.2 + 1.5 * c.mid);

    // the fringe field on a coarse grid: brightness where the two waves add.
    const N = 110;
    const cw = w / N, ch = h / N;
    const ink = Math.min(1, 0.45 + 0.55 * c.full);
    // the kick's wavefronts expanding from each source
    let wave = -1;
    if (c.phase < 0.5) wave = c.phase * 2;

    for (let iy = 0; iy <= N; iy++) {
      const y = iy * ch;
      for (let ix = 0; ix <= N; ix++) {
        const x = ix * cw;
        const d1 = Math.hypot(x - s1x, y - cy);
        const d2 = Math.hypot(x - s2x, y - cy);
        // the two waves
        const a1 = Math.cos(TAU * d1 / lambda - phase);
        const a2 = Math.cos(TAU * d2 / lambda - phase);
        // interference intensity: (a1+a2)^2 / 4, in 0..1
        const v = (a1 + a2) * 0.5;
        let b = v * v;
        // sharpen so the bright fringes are thin bands, the dark fringes dark
        b = Math.pow(b, 3);
        if (b < 0.22) continue;
        // the beams dim with range from the sources
        const range = Math.exp(-(d1 + d2) / (Math.hypot(w, h) * 0.7));
        let bright = b * range * (0.35 + 0.65 * c.full) * ink;
        // the kick's wavefronts: a bright ring crossing from each source
        if (wave >= 0) {
          const R = wave * Math.hypot(w, h) * 0.7;
          const band = Math.exp(-Math.pow((Math.min(d1, d2) - R) * 0.02, 2));
          bright += band * 0.5 * strike * range * ink;
        }
        if (bright < 0.06) continue;
        ctx.globalAlpha = Math.min(1, bright);
        ctx.fillStyle = "rgba(255,250,242,1)";
        ctx.fillRect(x, y, cw, ch);
      }
    }
    ctx.globalAlpha = 1;

    // the two sources burn steadily, flaring on the kick
    for (const sx of [s1x, s2x]) {
      const pr = Math.max(2, 3 * (1 + 1.5 * strike));
      const g = ctx.createRadialGradient(sx, cy, 0, sx, cy, pr * 7);
      g.addColorStop(0, `rgba(255,253,250,${0.6 + 0.4 * strike})`);
      g.addColorStop(1, "rgba(255,246,232,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(sx, cy, pr * 7, 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
