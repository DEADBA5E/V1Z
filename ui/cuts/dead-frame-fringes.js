// dead-frame-fringes — a ripple tank seen from above, its sources in the
// frame's corners, its interference drawn only where the frame is.
//
// Two pins dip in the tank on the beat, in antiphase corners, and their
// circular waves cross: where crest meets crest the light stands, and those
// loci — r₁ − r₂ = mλ — are hyperbolas with the corners as foci, the same
// fringes as Young's slits. The waves' frequency is locked to the track, one
// crest per beat from each pin, so the interference pattern breathes with
// the music instead of drifting. Only the rim band of the tank is lit: the
// fringes read as a moiré of light standing in the frame.
//
// On the music: the highs tighten the wavelength (finer fringes), the full
// band is the lamp, and for two bars after a drop all four corners dip at
// once — the pattern folds into a diamond lattice of light.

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

const BW = 144, BH = 81;
let dish = null, pixels = null, geo = null;

export default {
  name: "dead-frame-fringes",
  about: "a ripple tank's interference standing in the frame: hyperbolic fringes from two corners dipping on the beat, four after a drop, the highs tightening the wavelength",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beatLen = 60 / r.bpm;
    const d = lastDrop(r, t);
    const mn = Math.min(w, h);

    if (!dish) {
      dish = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(BW, BH) : Object.assign(document.createElement("canvas"), { width: BW, height: BH });
      pixels = dish.getContext("2d").createImageData(BW, BH);
    }
    // per-pixel geometry: the rim-band mask and the distances to the corners
    if (!geo || geo.w !== w || geo.h !== h) {
      const mask = new Float32Array(BW * BH);
      const dist = new Float32Array(BW * BH * 4);
      const band0 = 0.035 * mn, band1 = 0.125 * mn;
      for (let j = 0; j < BH; j++) {
        for (let i = 0; i < BW; i++) {
          const x = (i + 0.5) / BW * w, y = (j + 0.5) / BH * h;
          const dd = Math.min(x, w - x, y, h - y);
          let m = 0;
          if (dd < band1) m = dd <= band0 ? 1 : 1 - (dd - band0) / (band1 - band0);
          const o = j * BW + i;
          mask[o] = m;
          dist[o * 4] = Math.hypot(x, y);              // TL
          dist[o * 4 + 1] = Math.hypot(w - x, y);      // TR
          dist[o * 4 + 2] = Math.hypot(x, h - y);      // BL
          dist[o * 4 + 3] = Math.hypot(w - x, h - y);  // BR
        }
      }
      geo = { w, h, mask, dist };
    }

    // one crest per beat from each pin: ω locks to the tempo
    const om = TAU / beatLen;
    const lambda = mn * (0.17 - 0.10 * c.high);
    const k = TAU / lambda;
    const four = d && d.age < 2 * (60 / r.bpm) * 4 ? 1 : 0;
    const lamp = 0.42 + 0.58 * c.full;
    const px = pixels.data;
    const { mask, dist } = geo;
    const ph = om * t;
    for (let o = 0; o < BW * BH; o++) {
      const m = mask[o];
      const o4 = o * 4;
      if (m <= 0) { px[o4 + 3] = 0; continue; }
      let s = Math.cos(k * dist[o4] - ph) + Math.cos(k * dist[o4 + 3] - ph);
      let ns = 2;
      if (four) { s += Math.cos(k * dist[o4 + 1] - ph) + Math.cos(k * dist[o4 + 2] - ph); ns = 4; }
      s /= ns;
      const v = s * s;
      const a = Math.min(1, v * v * 1.5 * lamp * m);
      px[o4] = 255;
      px[o4 + 1] = 250;
      px[o4 + 2] = 242;
      px[o4 + 3] = a * 255;
    }
    dish.getContext("2d").putImageData(pixels, 0, 0);

    ctx.clearRect(0, 0, w, h);
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "medium";
    ctx.drawImage(dish, 0, 0, w, h);

    // the pins themselves, dipping on the beat
    const dip = Math.pow(1 - c.phase, 2);
    ctx.fillStyle = `rgba(255,255,252,${0.35 + 0.55 * dip})`;
    const pr = 1.6 + 1.4 * dip;
    const pins = four ? [[0, 0], [w, 0], [0, h], [w, h]] : [[0, 0], [w, h]];
    for (const [x, y] of pins) {
      ctx.beginPath(); ctx.arc(x, y, pr, 0, TAU); ctx.fill();
    }
  },
};
