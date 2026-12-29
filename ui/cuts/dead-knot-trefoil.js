// dead-knot-trefoil — the trefoil, the simplest real knot, as a lit wire
// tumbling over the scene.
//
// The trefoil is the (2,3) torus knot: a curve on a torus that winds twice
// round the long way and three times round the short,
//   r(th) = R + r·cos(q·th),  (x,y,z) = (r(th)·cos(p·th), r(th)·sin(p·th), r·sin(q·th))
// with (p,q) = (2,3). The wire is drawn back to front by its projected depth,
// so where the knot crosses itself the nearer strand passes over the farther,
// and the far side is dimmer than the near, which is what gives it its depth.
// The bass winds the knot tight (its tube shrinks), the mids carry its slow
// tumble, and the beat pulses the wire's thickness; a drop spins it fast and
// loosens it, then it settles over two bars. Light on nothing: the backdrop
// stays transparent through the knot's loops.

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
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-knot-trefoil",
  about: "the trefoil, the simplest real knot: a (2,3) torus knot drawn as a lit wire tumbling over the scene, nearer strand over farther and far side dim; the bass winds it tight, a drop spins it loose",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.42;

    // a drop spins the knot fast and loosens it, settling over two bars
    let flare = 0, spin = 0;
    if (d && d.age < 2 * beat) {
      const k = d.age / (2 * beat);
      flare = Math.sin(Math.PI * Math.min(1, k));
      spin = Math.pow(1 - k, 2);
    }

    const turn = t * (0.12 + 0.20 * c.mid) + spin * 4.0;
    const tilt = 0.62 + 0.16 * Math.sin(t * 0.05);
    const cosX = Math.cos(tilt), sinX = Math.sin(tilt);
    const cosY = Math.cos(turn), sinY = Math.sin(turn);

    // the knot's tube: the bass winds it tight, the treble opens the loop
    const rr = 0.42 * (0.72 + 0.42 * (1 - c.low) + 0.5 * flare);

    const P = 2, Q = 3, N = 240;
    const pts = new Array(N + 1);
    for (let i = 0; i <= N; i++) {
      const th = (i / N) * TAU;
      const rad = 1 + rr * Math.cos(Q * th);
      const x = rad * Math.cos(P * th);
      const y = rad * Math.sin(P * th);
      const z = rr * Math.sin(Q * th);
      // tilt about X, then yaw about Y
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
    segs.sort((a, b) => a[2] - b[2]);   // far to near

    const strike = Math.pow(1 - c.phase, 2);
    const glow = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;

    ctx.globalCompositeOperation = "lighter";
    for (let s = 0; s < SEGN; s++) {
      const [i0, i1, depth] = segs[s];
      const alpha = Math.min(1, (0.16 + 0.78 * depth) * (0.55 + 0.45 * c.full) + 0.35 * glow);
      const lw = Math.max(0.7, (0.8 + 2.3 * depth) * (1 + 0.6 * strike) * (S / 210));
      ctx.strokeStyle = `rgba(255,251,244,${alpha})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      for (let i = i0; i <= i1; i++) {
        const px = cx + pts[i][0] * S, py = cy + pts[i][1] * S;
        i === i0 ? ctx.moveTo(px, py) : ctx.lineTo(px, py);
      }
      ctx.stroke();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
