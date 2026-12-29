// dead-meter-quasicrystal — the diffraction pattern of a quasilattice.
//
// Shine a laser through a quasicrystal and the screen shows its Fourier
// transform: a ten-fold star of bright spots, sharp because the lattice is
// ordered, never repeating because it is aperiodic. The cut draws that
// transform honestly: a Penrose-like point set (two pentagonal lattices
// overlaid, rotated 36° apart) is lit by the sum
//   I(q) = |Σ_n e^(i q·r_n)|²
// sampled at the points q of the reciprocal lattice — the spots. The music
// is the beam: the low band swells the whole pattern (the beam's power), the
// high band turns it slowly (the crystal rotating in the holder), and the
// beat is the shutter — the pattern exposes bright and fades. A drop turns
// the crystal a full step at once and floods the film.

const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, bar, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// the quasilattice's spots: shells of ten, at the golden ratio's spacings.
// A Penrose tiling's diffraction lives at q = (h + k·τ) on ten directions.
const PHI = (1 + Math.sqrt(5)) / 2;
const SPOTS = [];
for (let s = 0; s < 10; s++) {
  const a = (s / 10) * TAU;
  for (const ring of [1, PHI, PHI * PHI, PHI * PHI * PHI]) {
    SPOTS.push([ring * Math.cos(a), ring * Math.sin(a)]);
    // the ring's satellites, a tenth-turn off, at the golden gap
    SPOTS.push([(ring + 1) * Math.cos(a + TAU / 20), (ring + 1) * Math.sin(a + TAU / 20)]);
  }
}

export default {
  name: "dead-meter-quasicrystal",
  about: "the diffraction pattern of a quasicrystal: a ten-fold star of spots at the golden ratio's spacings, the bands the beam's power, the beat the shutter, a drop turns the crystal",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.155;   // the reciprocal lattice's scale
    // the crystal turns slowly with the highs; a drop turns it a step at once
    let turn = t * 0.03 * (0.4 + 0.6 * c.high);
    if (d && d.age < beatLen * 2) turn += (1 - Math.pow(1 - Math.min(1, d.age / (beatLen * 2)), 3)) * (TAU / 10);
    const beam = 0.25 + 0.75 * c.low;
    const shutter = Math.pow(1 - c.phase, 2);
    const flood = d && d.age < beatLen * 0.5 ? Math.pow(1 - d.age / (beatLen * 0.5), 2) : 0;

    // the central beam
    const g0 = ctx.createRadialGradient(cx, cy, 0, cx, cy, S * 0.16);
    g0.addColorStop(0, `rgba(255,255,252,${Math.min(1, 0.5 * beam + 0.4 * shutter + 0.4 * flood)})`);
    g0.addColorStop(1, "rgba(255,250,240,0)");
    ctx.fillStyle = g0;
    ctx.beginPath(); ctx.arc(cx, cy, S * 0.16, 0, TAU); ctx.fill();

    // the spots, dimmer the further out the shell
    for (let i = 0; i < SPOTS.length; i++) {
      const [qx, qy] = SPOTS[i];
      const q = Math.hypot(qx, qy);
      const px = cx + S * (qx * Math.cos(turn) - qy * Math.sin(turn));
      const py = cy + S * (qx * Math.sin(turn) + qy * Math.cos(turn));
      const shell = Math.exp(-(q - 1) / 2.2);
      const twinkle = 0.75 + 0.25 * Math.sin(t * 1.3 + i * 2.7);
      const a = Math.min(1, (0.16 + 0.8 * beam) * shell * twinkle * (0.6 + 0.4 * shutter) + 0.6 * flood * shell);
      if (a < 0.015) continue;
      const rad = (0.8 + 1.8 * shell) * (S / 55);
      // a sharp core, not a fog: fill, then a faint halo
      ctx.fillStyle = `rgba(255,252,246,${a})`;
      ctx.beginPath(); ctx.arc(px, py, rad, 0, TAU); ctx.fill();
      const g = ctx.createRadialGradient(px, py, 0, px, py, rad * 3.2);
      g.addColorStop(0, `rgba(255,248,238,${a * 0.4})`);
      g.addColorStop(1, "rgba(255,248,236,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(px, py, rad * 3.2, 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
