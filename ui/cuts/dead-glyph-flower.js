// dead-glyph-flower — the flower of life, tiled as far as the frame holds.
//
// Nineteen circles grown one into the next make the flower; here the same
// compass step is never lifted, so the six-petal flower repeats across the
// whole frame in a hexagonal lattice. A column of light rides one axis of the
// lattice on the mids and highs; every beat brightens the circles' crossings,
// the vesicae; a drop sweeps a wave of ink out from the middle, as if the
// compass had been dragged across the whole sheet at once. Light on nothing.

const TAU = Math.PI * 2, SQ3 = Math.sqrt(3);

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

// the lattice centres in a rotated frame, cached per (radius, angle, size)
let cache = null;
function lattice(rad, ang, w, h) {
  const key = `${rad.toFixed(1)}|${ang.toFixed(3)}|${w}x${h}`;
  if (cache && cache.key === key) return cache.pts;
  const ca = Math.cos(ang), sa = Math.sin(ang);
  const cw = Math.hypot(w, h);                 // worst-case span under rotation
  const pts = [];
  const nx = Math.ceil(cw / rad / 2) + 1, ny = Math.ceil(cw / (rad * SQ3 / 2)) + 1;
  for (let iy = -ny; iy <= ny; iy++) {
    for (let ix = -nx; ix <= nx; ix++) {
      const x = (ix + (iy % 2 ? 0.5 : 0)) * rad, y = iy * rad * SQ3 / 2;
      if (Math.hypot(x, y) > cw / 2 + rad) continue;
      pts.push([x * ca - y * sa + w / 2, x * sa + y * ca + h / 2]);
    }
  }
  cache = { key, pts };
  return pts;
}

export default {
  name: "dead-glyph-flower",
  about: "the flower of life tiled across the whole frame; a column of light rides the lattice with the mids, the vesicae flash on the beat, a drop drags the compass across the sheet",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const rad = Math.min(w, h) * 0.115 * (1 + 0.04 * c.low * Math.sin(t * 1.3));
    const ang = 0.05 * t + 0.3 * c.mid * Math.sin(t * 0.17);
    const pts = lattice(rad, ang, w, h);

    const strike = Math.pow(1 - c.phase, 2);
    const ink = Math.min(1, 0.30 + 0.55 * c.full);

    // the column of light: one lattice direction glows, sliding with the highs
    const colAng = Math.round((ang % (TAU / 6)) / (TAU / 6)) * (TAU / 6);
    const ca = Math.cos(colAng + ang), sa = Math.sin(colAng + ang);

    // a drop: a wavefront of ink from the middle, out and gone, over six beats
    let front = -1;
    if (d && d.age < 6 * beat) front = d.age / (6 * beat);

    // batch the circles into a few brightness bands, one path each
    const NB = 6;
    const alphas = new Array(NB).fill(0);
    for (const [x, y] of pts) {
      const dx = x - w / 2, dy = y - h / 2;
      const dist = Math.hypot(dx, dy) / (Math.min(w, h) * 0.62);
      let a = 0.10 * ink;
      // the column: bright where the point sits near the lit line
      const u = dx * ca + dy * sa, v = -dx * sa + dy * ca;
      const col = Math.exp(-Math.pow(v / (rad * 1.6), 2)) * (0.5 + 0.5 * Math.sin(u / rad - t * 2.2));
      a += 0.20 * col * (0.3 + 0.7 * c.high) * ink;
      // the drop's front
      if (front >= 0) a += 0.5 * Math.exp(-Math.pow((dist - front * 1.3) * 6, 2));
      // the crossings flash on the beat, near the middle
      a += 0.10 * strike * Math.max(0, 1 - dist);
      if (a < 0.02) continue;
      const band = Math.min(NB - 1, Math.floor(a / (0.65 / NB)));
      alphas[band] = Math.max(alphas[band], (band + 1) / NB * 0.65);
      bands[band].push([x, y]);
    }
    for (let band = 0; band < NB; band++) {
      if (!bands[band].length) continue;
      ctx.beginPath();
      for (const [x, y] of bands[band]) { ctx.moveTo(x + rad, y); ctx.arc(x, y, rad, 0, TAU); }
      ctx.strokeStyle = `rgba(255,249,240,${alphas[band]})`;
      ctx.lineWidth = Math.max(0.6, rad * 0.016 * (1 + 0.6 * strike));
      ctx.stroke();
      bands[band].length = 0;
    }

    ctx.globalCompositeOperation = "source-over";
  },
};

// per-band circle lists, reused every frame
const bands = [[], [], [], [], [], []];
