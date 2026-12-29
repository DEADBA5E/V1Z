// dead-knot-tie — the knot ties itself: a circle coils into a trefoil and
// back, and the drop ties it.
//
// The trefoil is the (2,3) torus knot
//   r(th) = R + r·cos(q·th),  (x,y,z) = (r(th)·cos(p·th), r(th)·sin(p·th), r·sin(q·th))
// with (p,q) = (2,3); when its tube radius is zero it collapses to the plain
// circle. So one honest number — the tube radius — runs the knot from an
// unknot to the trefoil. The full trefoil is always there as a faint ghost,
// the knot's destination, and the wire itself breathes between loose and
// tight, drawn bright; a drop snaps the wire into the ghost — fully tied —
// holds it through a flash, and lets it slowly unwind. Tumbled slowly by the
// mids and drawn back to front, near side bright and far dim. Light on
// nothing.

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
  name: "dead-knot-tie",
  about: "the knot ties itself: the tube radius of the (2,3) torus knot runs it from a circle to the trefoil; the full trefoil ghosts behind it, the wire breathes, and a drop snaps it tight then unwinds",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.44;

    const ambient = 0.70 + 0.25 * Math.sin(t * 0.13);
    let lambda = ambient;
    let flash = 0;
    if (d && d.age < 2 * beat) {
      const snap = Math.min(1, d.age / (0.22 * beat));
      const relax = Math.pow(1 - Math.max(0, (d.age - 0.22 * beat) / (1.78 * beat)), 2);
      lambda = ambient + (1 - ambient) * snap * relax;
      if (d.age < beat) flash = Math.pow(1 - d.age / beat, 2);
    }

    const turn = t * (0.10 + 0.16 * c.mid);
    const tilt = 0.55 + 0.15 * Math.sin(t * 0.05);
    const cosX = Math.cos(tilt), sinX = Math.sin(tilt);
    const cosY = Math.cos(turn), sinY = Math.sin(turn);

    const strike = Math.pow(1 - c.phase, 2);

    // project one knot (given its tube radius) into segments sorted by depth
    const knotSegs = (rr) => {
      const P = 2, Q = 3, N = 240;
      const pts = new Array(N + 1);
      for (let i = 0; i <= N; i++) {
        const th = (i / N) * TAU;
        const rad = 1 + rr * Math.cos(Q * th);
        const x = rad * Math.cos(P * th);
        const y = rad * Math.sin(P * th);
        const z = rr * Math.sin(Q * th);
        const y1 = y * cosX - z * sinX, z1 = y * sinX + z * cosX;
        pts[i] = [x * cosY + z1 * sinY, y1, -x * sinY + z1 * cosY];
      }
      let zmin = 1e9, zmax = -1e9;
      for (let i = 0; i <= N; i++) { const z = pts[i][2]; if (z < zmin) zmin = z; if (z > zmax) zmax = z; }
      const zr = Math.max(1e-6, zmax - zmin);
      const SEGN = 40;
      const segs = [];
      for (let s = 0; s < SEGN; s++) {
        const i0 = Math.round((s / SEGN) * N), i1 = Math.round(((s + 1) / SEGN) * N);
        let z = 0;
        for (let i = i0; i <= i1; i++) z += pts[i][2];
        segs.push([i0, i1, (z / (i1 - i0 + 1) - zmin) / zr]);
      }
      segs.sort((a, b) => a[2] - b[2]);
      return { pts, segs };
    };

    const drawWire = (rr, bright, extra) => {
      const { pts, segs } = knotSegs(rr);
      for (let s = 0; s < segs.length; s++) {
        const [i0, i1, depth] = segs[s];
        const alpha = Math.min(1, (0.15 + 0.75 * depth) * bright + extra);
        const lw = Math.max(0.7, (0.8 + 2.3 * depth) * (1 + 0.6 * strike) * (S / 200));
        ctx.strokeStyle = `rgba(255,251,244,${alpha})`;
        ctx.lineWidth = lw;
        ctx.beginPath();
        for (let i = i0; i <= i1; i++) {
          const px = cx + pts[i][0] * S, py = cy + pts[i][1] * S;
          i === i0 ? ctx.moveTo(px, py) : ctx.lineTo(px, py);
        }
        ctx.stroke();
      }
    };

    ctx.globalCompositeOperation = "lighter";
    // the ghost: the full trefoil, the knot's destination
    drawWire(0.46, 0.10 + 0.08 * c.full, 0);
    // the wire: the knot as it is now, breathing
    drawWire(0.46 * lambda, 0.55 + 0.45 * c.full, 0.4 * flash);
    ctx.globalCompositeOperation = "source-over";
  },
};
