// dead-knot-figure8 — the figure-eight knot, drawn as a ribbon that twists
// with its framing.
//
// The figure-eight knot is the knot with four crossings (4₁), the only knot
// with that few, and it is amphichiral — the same as its mirror image. It is
// not a torus knot; it is parametrised here as
//   x = (2 + cos 2t) cos 3t,  y = (2 + cos 2t) sin 3t,  z = sin 4t
// and drawn not as a wire but as a flat ribbon carried around the curve: at
// each point the ribbon lies in the plane of the tangent and a fixed
// reference normal, so the ribbon's twist (its writhe) is the knot's own.
// The ribbon is filled translucent, back to front by its projected depth, so
// where it passes over itself the near band lies over the far. The bass
// widens the ribbon, the mids tumble it, the beat brightens it; a drop spins
// the whole knot and lets the ribbon flare wide. Light on nothing.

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
  name: "dead-knot-figure8",
  about: "the figure-eight knot, the four-crossing amphichiral knot, drawn as a ribbon that twists with its framing, translucent back to front; the bass widens it, a drop spins and flares it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.30;

    let flare = 0, spin = 0;
    if (d && d.age < 2 * beat) {
      const k = d.age / (2 * beat);
      flare = Math.sin(Math.PI * Math.min(1, k));
      spin = Math.pow(1 - k, 2);
    }

    const turn = t * (0.11 + 0.17 * c.mid) + spin * 3.5;
    const tilt = 0.55 + 0.18 * Math.sin(t * 0.045);
    const cosX = Math.cos(tilt), sinX = Math.sin(tilt);
    const cosY = Math.cos(turn), sinY = Math.sin(turn);

    const hw = 0.075 * (0.7 + 0.9 * c.low) * (1 + 1.2 * flare);   // half ribbon width

    const N = 160;
    const pts = new Array(N + 1);
    for (let i = 0; i <= N; i++) {
      const th = (i / N) * TAU;
      const k = 2 + Math.cos(2 * th);
      const x = k * Math.cos(3 * th);
      const y = k * Math.sin(3 * th);
      const z = Math.sin(4 * th);
      const y1 = y * cosX - z * sinX, z1 = y * sinX + z * cosX;
      pts[i] = [x * cosY + z1 * sinY, y1, -x * sinY + z1 * cosY];
    }
    // the centreline and the two ribbon edges, in projected space
    const rib = new Array(N);   // each: [cx, cy, depth] of centre, plus two edge points
    for (let i = 0; i < N; i++) {
      const a = pts[i], b = pts[i + 1];
      // tangent and a normal in 3-space (reference up = z-axis of the knot's frame)
      let tx = b[0] - a[0], ty = b[1] - a[1], tz = b[2] - a[2];
      const tl = Math.hypot(tx, ty, tz) || 1;
      tx /= tl; ty /= tl; tz /= tl;
      // normal = tangent x (0,0,1), normalised; well-defined since the knot never runs vertical
      let nx = ty, ny = -tx, nz = 0;
      const nl = Math.hypot(nx, ny) || 1;
      nx /= nl; ny /= nl;
      // ribbon edge = centre ± hw * normal (still in the knot's local frame), then tumble
      const mid = a;
      for (const s of [-1, 1]) {
        const ex = mid[0] + s * hw * nx, ey = mid[1] + s * hw * ny, ez = mid[2] + s * hw * nz;
        const y1 = ey * cosX - ez * sinX, z1 = ey * sinX + ez * cosX;
        rib[i] = rib[i] || [];
        rib[i].push([cx + (ex * cosY + z1 * sinY) * S, cy + y1 * S, -ex * sinY + z1 * cosY]);
      }
      // centre depth for sorting
      const y1 = mid[1] * cosX - mid[2] * sinX, z1 = mid[1] * sinX + mid[2] * cosX;
      rib[i].depth = -mid[0] * sinY + z1 * cosY;
    }

    let zmin = 1e9, zmax = -1e9;
    for (let i = 0; i < N; i++) { const z = rib[i].depth; if (z < zmin) zmin = z; if (z > zmax) zmax = z; }
    const zr = Math.max(1e-6, zmax - zmin);

    const order = new Array(N);
    for (let i = 0; i < N; i++) order[i] = i;
    order.sort((a, b) => rib[a].depth - rib[b].depth);

    const strike = Math.pow(1 - c.phase, 2);
    const glow = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;

    ctx.globalCompositeOperation = "lighter";
    // fill the quads back to front, bucketed by depth into few paths
    const B = 12;
    for (let g = 0; g < B; g++) {
      const a0 = Math.floor((g / B) * N), a1 = Math.floor(((g + 1) / B) * N);
      if (a1 <= a0) continue;
      const depth = (rib[order[Math.floor((a0 + a1) / 2)]].depth - zmin) / zr;
      const alpha = Math.min(1, (0.10 + 0.30 * depth) * (0.6 + 0.4 * c.full) + 0.3 * glow);
      ctx.fillStyle = `rgba(255,250,242,${alpha})`;
      ctx.beginPath();
      for (let s = a0; s < a1; s++) {
        const i = order[s];
        const j = (i + 1) % N;
        ctx.moveTo(rib[i][0][0], rib[i][0][1]);
        ctx.lineTo(rib[i][1][0], rib[i][1][1]);
        ctx.lineTo(rib[j][1][0], rib[j][1][1]);
        ctx.lineTo(rib[j][0][0], rib[j][0][1]);
        ctx.closePath();
      }
      ctx.fill();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
