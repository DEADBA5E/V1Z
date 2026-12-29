// dead-grid-conformal — a square grid folded by the map w = zᵅ.
//
// A conformal map keeps every crossing at a right angle while bending the
// lines, and w = zᵅ is the plainest one: at α = 1 the grid is a grid, at
// α = 2 the straight lines have folded into confocal parabolas, every corner
// still square. The cut runs the grid of the right half-plane through
// w = rᵅ·e^{iαθ}, so the bass folds it flat-to-parabolic, the mids turn the
// whole figure, and a drop over-folds it past the parabolas for a beat before
// it relaxes. The image is framed to the grid's own radius, so it always
// fills the scene. Light on nothing: only the folded lines are drawn.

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

const XMIN = 0.05, XMAX = 3.0, YMAX = 2.5;
const NV = 11, NH = 13, PTS = 36;
const NPT = (NV + NH) * (PTS + 1);
const WU = new Float32Array(NPT), WV = new Float32Array(NPT);

export default {
  name: "dead-grid-conformal",
  about: "a square grid folded by w = zᵅ: the bass folds it flat-to-parabolic, the mids turn the figure, a drop over-folds it past the parabolas",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);
    const strike = Math.pow(1 - c.phase, 2);
    const dropGlow = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;

    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * 0.45;
    const alpha = Math.min(2.2, 1.15 + 0.85 * c.low + 1.05 * dropGlow);
    const half = alpha / 2;
    const rot = 0.18 * t + 0.7 * c.mid;
    const cosR = Math.cos(rot), sinR = Math.sin(rot);

    // fold every grid point once, tracking the figure's radius to frame it
    let maxr = 1e-6, idx = 0;
    const xstep = Math.pow(XMAX / XMIN, 1 / (NV - 1));
    for (let k = 0; k < NV; k++) {
      const x = XMIN * Math.pow(xstep, k);
      for (let p = 0; p <= PTS; p++, idx++) {
        const y = -YMAX + 2 * YMAX * (p / PTS);
        const r2 = x * x + y * y;
        const rr = Math.pow(r2, half);
        const a = alpha * Math.atan2(y, x);
        const u = rr * Math.cos(a), v = rr * Math.sin(a);
        WU[idx] = u; WV[idx] = v;
        const m = u * u + v * v; if (m > maxr) maxr = m;
      }
    }
    for (let k = 0; k < NH; k++) {
      const y = -YMAX + 2 * YMAX * (k / (NH - 1));
      for (let p = 0; p <= PTS; p++, idx++) {
        const x = XMIN + (XMAX - XMIN) * (p / PTS);
        const r2 = x * x + y * y;
        const rr = Math.pow(r2, half);
        const a = alpha * Math.atan2(y, x);
        const u = rr * Math.cos(a), v = rr * Math.sin(a);
        WU[idx] = u; WV[idx] = v;
        const m = u * u + v * v; if (m > maxr) maxr = m;
      }
    }
    const S = R / Math.sqrt(maxr);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    const aLine = Math.min(1, 0.72 + 0.20 * c.full + 0.25 * dropGlow);

    // the two families, each one batched path, with the rotation applied
    for (const [L0, L1, alpha_ ] of [[0, NV, aLine], [NV, NV + NH, aLine * 0.85]]) {
      ctx.beginPath();
      for (let L = L0; L < L1; L++) {
        const base = L * (PTS + 1);
        for (let p = 0; p <= PTS; p++) {
          const u = WU[base + p], v = WV[base + p];
          const ru = u * cosR - v * sinR, rv = u * sinR + v * cosR;
          const sx = cx + ru * S, sy = cy - rv * S;
          if (p === 0) ctx.moveTo(sx, sy); else ctx.lineTo(sx, sy);
        }
      }
      ctx.strokeStyle = `rgba(255,250,244,${alpha_})`;
      ctx.lineWidth = 1.2;
      ctx.stroke();
    }

    // the image of the real axis brightens on the beat
    ctx.beginPath();
    for (let p = 0; p <= PTS; p++) {
      const x = XMIN + (XMAX - XMIN) * (p / PTS);
      const rr = Math.pow(x * x, half);
      const u = rr, v = 0; // atan2(0, x) = 0
      const ru = u * cosR - v * sinR, rv = u * sinR + v * cosR;
      const sx = cx + ru * S, sy = cy - rv * S;
      if (p === 0) ctx.moveTo(sx, sy); else ctx.lineTo(sx, sy);
    }
    ctx.strokeStyle = `rgba(255,255,250,${0.30 + 0.55 * strike})`;
    ctx.lineWidth = 1.4;
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
