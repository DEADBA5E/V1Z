// dead-knot-seifert — the Seifert surface of the trefoil, as its level curves.
//
// The trefoil bounds a Seifert surface of genus one: a disk grown a twisted
// band. The surface is parametrised between its core circle and its trefoil
// boundary,
//   S(u,v) = ((1 + v·cos(3u/2))·cos u,  (1 + v·cos(3u/2))·sin u,  v·sin(3u/2)),
//   u ∈ [0,4π], v ∈ [0,1]
// — at v = 0 it is the unit circle, at v = 1 the (2,3) torus knot. Drawn here
// as its level curves, one for each v: a circle nested inside ever-twisting
// curves that grow outward into the trefoil, so the surface reads as the
// stack of its contours, the outermost the knot itself and drawn brightest.
// Tumbled slowly, back to front by depth, the near side bright and the far
// dim. The mids tumble the surface, the beat brightens the near side; a drop
// spins the whole surface and lets the trefoil glow. Light on nothing.

const TAU = Math.PI * 2;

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
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-knot-seifert",
  about: "the Seifert surface of the trefoil as its level curves: a circle nested inside ever-twisting curves growing outward to the trefoil, the knot itself brightest; the mids tumble it, a drop spins and glows it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.40;

    let spin = 0;
    if (d && d.age < 2 * beat) {
      const k = d.age / (2 * beat);
      spin = Math.pow(1 - k, 2);
    }

    const turn = t * (0.09 + 0.15 * c.mid) + spin * 4.0;
    const tilt = 0.38 + 0.14 * Math.sin(t * 0.04);
    const cosX = Math.cos(tilt), sinX = Math.sin(tilt);
    const cosY = Math.cos(turn), sinY = Math.sin(turn);

    const LATS = 9;
    const NL = 140;
    const strike = Math.pow(1 - c.phase, 2);
    const glow = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;

    // gather all segments across the latitudes, then sort by depth
    const segs = [];
    let zmin = 1e9, zmax = -1e9;
    for (let vi = 1; vi <= LATS; vi++) {
      const v = 0.4 + 0.6 * (vi / LATS);
      let prev = null;
      for (let s = 0; s <= NL; s++) {
        const u = (s / NL) * 4 * Math.PI;
        const x = (1 + v * Math.cos(1.5 * u)) * Math.cos(u);
        const y = (1 + v * Math.cos(1.5 * u)) * Math.sin(u);
        const z = v * Math.sin(1.5 * u);
        const y1 = y * cosX - z * sinX, z1 = y * sinX + z * cosX;
        const p = [cx + (x * cosY + z1 * sinY) * S, cy + y1 * S, -x * sinY + z1 * cosY];
        if (prev) segs.push([prev[0], prev[1], p[0], p[1], (prev[2] + p[2]) / 2, v]);
        prev = p;
      }
    }
    for (const s of segs) { if (s[4] < zmin) zmin = s[4]; if (s[4] > zmax) zmax = s[4]; }
    const zr = Math.max(1e-6, zmax - zmin);
    segs.sort((a, b) => a[4] - b[4]);

    ctx.globalCompositeOperation = "lighter";
    const B = 12;
    for (let g = 0; g < B; g++) {
      const a0 = Math.floor((g / B) * segs.length), a1 = Math.floor(((g + 1) / B) * segs.length);
      if (a1 <= a0) continue;
      const mid = segs[Math.floor((a0 + a1) / 2)];
      const depth = (mid[4] - zmin) / zr;
      const v = mid[5];
      const ridge = 0.45 + 0.55 * v;
      const alpha = Math.min(1, (0.10 + 0.62 * depth) * (0.5 + 0.5 * c.full) * (0.5 + 0.5 * ridge) + 0.35 * glow * v);
      const lw = Math.max(0.5, (0.6 + 1.7 * depth) * (0.6 + 0.7 * v) * (1 + 0.5 * strike) * (S / 180));
      ctx.strokeStyle = `rgba(255,251,244,${alpha})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      for (let k = a0; k < a1; k++) {
        ctx.moveTo(segs[k][0], segs[k][1]);
        ctx.lineTo(segs[k][2], segs[k][3]);
      }
      ctx.stroke();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
