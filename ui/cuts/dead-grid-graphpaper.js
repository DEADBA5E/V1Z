// dead-grid-graphpaper — a sheet of graph paper bending on the bass.
//
// A flat, square grid of graph-paper lines is bent by a travelling transverse
// wave, the way a membrane or a flag deforms: the vertical lines are displaced
// sideways by d(y, t) and the horizontal lines up and down by d(x, t), where
//   d(s, t) = A_b·sin(k_b·s − ω·t) + A_m·sin(k_m·s + ω·t) + A_h·sin(k_h·s − 2ω·t).
// The bass sets the big slow fold, the mids a shorter ripple, the highs a fine
// shimmer, and the wave keeps travelling so the paper is always breathing.
// Every beat a bright crease runs down the sheet; a drop folds it hard and
// lets it settle. Light on nothing: only the bent lines are drawn.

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

const NX = 14, NY = 10, SEG = 48;

export default {
  name: "dead-grid-graphpaper",
  about: "a sheet of graph paper bending on the bass: the lows fold it, the mids ripple it, the highs shimmer it; every beat a bright crease, a drop folds it hard",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);
    const strike = Math.pow(1 - c.phase, 2);
    const dropFold = d && d.age < beat * 2 ? Math.pow(1 - d.age / (beat * 2), 2) : 0;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const TAU = Math.PI * 2;
    const Ab = (0.30 + 0.65 * c.low) * w * 0.12 + 0.32 * w * dropFold;
    const Am = 0.22 * w * c.mid;
    const Ah = 0.05 * w * c.high;
    const om = 1.6 + 3 * c.full;
    // the beat's crease runs down the sheet along this coordinate
    const crease = c.phase;

    const disp = (s, L, phi) => Ab * Math.sin(TAU * s / L - om * t + phi) + Am * Math.sin(TAU * 2.4 * s / L + om * t + phi * 2) + Ah * Math.sin(TAU * 8 * s / L - 2 * om * t);

    // vertical lines bend sideways with the wave over y
    ctx.beginPath();
    for (let i = 0; i <= NX; i++) {
      const x = (i / NX) * w;
      for (let k = 0; k <= SEG; k++) {
        const y = (k / SEG) * h;
        const dx = disp(y, h, 0) + 0.06 * w * strike * Math.sin(TAU * (y / h - crease) * 1);
        if (k === 0) ctx.moveTo(x + dx, y); else ctx.lineTo(x + dx, y);
      }
    }
    ctx.strokeStyle = `rgba(255,250,244,${Math.min(1, 0.62 + 0.25 * c.full)})`;
    ctx.lineWidth = 1.1;
    ctx.stroke();

    // horizontal lines bend up and down with the wave over x
    ctx.beginPath();
    for (let j = 0; j <= NY; j++) {
      const y = (j / NY) * h;
      for (let k = 0; k <= SEG; k++) {
        const x = (k / SEG) * w;
        const dy = disp(x, w, Math.PI / 2) + 0.06 * h * strike * Math.sin(TAU * (x / w - crease));
        if (k === 0) ctx.moveTo(x, y + dy); else ctx.lineTo(x, y + dy);
      }
    }
    ctx.strokeStyle = `rgba(255,250,244,${Math.min(1, 0.62 + 0.25 * c.full)})`;
    ctx.lineWidth = 1.1;
    ctx.stroke();

    // a bright crease across the sheet, riding the beat
    const cy = crease * h;
    ctx.strokeStyle = `rgba(255,255,250,${0.5 * strike})`;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(0, cy);
    ctx.lineTo(w, cy);
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
