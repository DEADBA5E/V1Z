// dead-knot-cinquefoil — the cinquefoil, Solomon's seal, a pentagram strung
// with beads.
//
// The cinquefoil is the (5,2) torus knot: five turns round the long way, two
// round the short,
//   r(th) = R + r·cos(q·th),  (x,y,z) = (r(th)·cos(p·th), r(th)·sin(p·th), r·sin(q·th))
// with (p,q) = (5,2), so seen down its axis it is the pentagram. It is held
// nearly face-on and only wobbles, so the star always reads. A faint thread
// traces the knot's path, and on it sit bright beads, one per step of the
// curve; a bead's size and brightness fall with its projected depth, so the
// points of the star that lean toward you are fat and bright and the ones
// leaning away are dim. The bass fattens the beads, the mids rock the star,
// the beat swells them; a drop loosens the knot and flares every bead. Light
// on nothing: the backdrop shows through the star.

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
  name: "dead-knot-cinquefoil",
  about: "the cinquefoil, Solomon's seal: the (5,2) torus knot held nearly face-on as a pentagram, a faint thread strung with beads whose size and brightness fall with depth; the bass fattens them, a drop flares them",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.43;

    let flare = 0, spin = 0;
    if (d && d.age < 2 * beat) {
      const k = d.age / (2 * beat);
      flare = Math.sin(Math.PI * Math.min(1, k));
      spin = Math.pow(1 - k, 2);
    }

    const turn = t * 0.10 + spin * 3.0;
    const tilt = 0.30 + 0.18 * Math.sin(t * 0.04);
    const cosX = Math.cos(tilt), sinX = Math.sin(tilt);
    const cosY = Math.cos(turn), sinY = Math.sin(turn);

    const rr = 0.40 * (0.8 + 0.35 * (1 - c.low) + 0.5 * flare);

    const P = 5, Q = 2, N = 80;
    const px = new Float64Array(N), py = new Float64Array(N), pz = new Float64Array(N);
    let zmin = 1e9, zmax = -1e9;
    for (let i = 0; i < N; i++) {
      const th = (i / N) * TAU;
      const rad = 1 + rr * Math.cos(Q * th);
      const x = rad * Math.cos(P * th);
      const y = rad * Math.sin(P * th);
      const z = rr * Math.sin(Q * th);
      const y1 = y * cosX - z * sinX, z1 = y * sinX + z * cosX;
      const x2 = x * cosY + z1 * sinY, z2 = -x * sinY + z1 * cosY;
      px[i] = cx + x2 * S; py[i] = cy + y1 * S; pz[i] = z2;
      if (z2 < zmin) zmin = z2; if (z2 > zmax) zmax = z2;
    }
    const zr = Math.max(1e-6, zmax - zmin);

    const strike = Math.pow(1 - c.phase, 2);
    const glow = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;

    // the faint thread, so the pentagram's path reads between the beads
    ctx.globalCompositeOperation = "lighter";
    const STEPS = 160;
    ctx.beginPath();
    for (let i = 0; i <= STEPS; i++) {
      const th = (i / STEPS) * TAU;
      const rad = 1 + rr * Math.cos(Q * th);
      const x = rad * Math.cos(P * th);
      const y = rad * Math.sin(P * th);
      const z = rr * Math.sin(Q * th);
      const y1 = y * cosX - z * sinX, z1 = y * sinX + z * cosX;
      const x2 = x * cosY + z1 * sinY, z2 = -x * sinY + z1 * cosY;
      const sx = cx + x2 * S, sy = cy + y1 * S;
      i === 0 ? ctx.moveTo(sx, sy) : ctx.lineTo(sx, sy);
    }
    ctx.strokeStyle = `rgba(255,250,240,${0.16 + 0.10 * c.full + 0.15 * glow})`;
    ctx.lineWidth = Math.max(1, (S / 220));
    ctx.stroke();

    // the beads, far to near, bucketed by depth for few fills
    const idx = new Array(N);
    for (let i = 0; i < N; i++) idx[i] = i;
    idx.sort((a, b) => pz[a] - pz[b]);
    const base = (S / 200) * (4.5 + 3.0 * c.low);

    const B = 6;
    for (let g = 0; g < B; g++) {
      const a0 = Math.floor((g / B) * N), a1 = Math.floor(((g + 1) / B) * N);
      const depth = ((pz[idx[a0]] + pz[idx[Math.max(a0, a1 - 1)]]) / 2 - zmin) / zr;
      const alpha = Math.min(1, (0.30 + 0.65 * depth) * (0.55 + 0.45 * c.full) + 0.35 * glow);
      ctx.fillStyle = `rgba(255,252,246,${alpha})`;
      ctx.beginPath();
      for (let k = a0; k < a1; k++) {
        const i = idx[k];
        const depthB = (pz[i] - zmin) / zr;
        const rad = Math.max(1.1, base * (0.55 + 0.85 * depthB) * (1 + 0.4 * strike) * (1 + 0.6 * flare));
        ctx.moveTo(px[i] + rad, py[i]);
        ctx.arc(px[i], py[i], rad, 0, TAU);
      }
      ctx.fill();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
