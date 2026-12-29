// dead-knot-celtic — a Celtic knot: one continuous band, interwoven over and
// under itself, turning slowly in the plane.
//
// Celtic knotwork is a single closed band laced so that every crossing
// alternates over, under. Here the band is the (5,3) torus knot projected flat
// — ten crossings — drawn as a thick ribbon, and at each crossing the strand
// in front passes unbroken while a gap opens in the strand behind, so the
// weave reads over/under. The whole knot turns slowly in the plane (so the
// weave is preserved). The bass widens the ribbon, the beat brightens it, the
// mids speed its turn; a drop lets the ribbon flare wide and glow. Light on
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

// the (5,3) torus knot, projected flat, in local coordinates, with its
// self-crossings computed once
const P = 5, Q = 3, R = 1.6, RR = 1.0, N = 240;
let local = null;   // { xs, ys, zs, crossings }

function knotLocal() {
  if (local) return local;
  const xs = new Float64Array(N), ys = new Float64Array(N), zs = new Float64Array(N);
  for (let i = 0; i < N; i++) {
    const th = (i / N) * TAU;
    const rad = R + RR * Math.cos(Q * th);
    xs[i] = rad * Math.cos(P * th);
    ys[i] = rad * Math.sin(P * th);
    zs[i] = RR * Math.sin(Q * th);
  }
  // self-crossings: pairs of non-adjacent segments that cross
  const crossings = [];
  for (let i = 0; i < N; i++) {
    const ax = xs[i], ay = ys[i], bx = xs[(i + 1) % N], by = ys[(i + 1) % N];
    const r1x = bx - ax, r1y = by - ay;
    for (let j = i + 2; j < N; j++) {
      if (i === 0 && j === N - 1) continue;   // wrap-adjacent
      const cx = xs[j], cy = ys[j], dx = xs[(j + 1) % N], dy = ys[(j + 1) % N];
      const r2x = dx - cx, r2y = dy - cy;
      const den = r1x * r2y - r1y * r2x;
      if (Math.abs(den) < 1e-12) continue;
      const s = ((cx - ax) * r2y - (cy - ay) * r2x) / den;
      const t = ((cx - ax) * r1y - (cy - ay) * r1x) / den;
      if (s > 0.0005 && s < 0.9995 && t > 0.0005 && t < 0.9995) {
        const lx = ax + s * r1x, ly = ay + s * r1y;
        const za = zs[i] + s * (zs[(i + 1) % N] - zs[i]);
        const zb = zs[j] + t * (zs[(j + 1) % N] - zs[j]);
        const li = Math.hypot(r1x, r1y) || 1, lj = Math.hypot(r2x, r2y) || 1;
        // larger z passes in front (over); its strand is unbroken
        if (za >= zb) crossings.push([lx, ly, r1x / li, r1y / li, r2x / lj, r2y / lj]);
        else crossings.push([lx, ly, r2x / lj, r2y / lj, r1x / li, r1y / li]);
      }
    }
  }
  local = { xs, ys, crossings };
  return local;
}

export default {
  name: "dead-knot-celtic",
  about: "a Celtic knot: one continuous band (the (5,3) torus knot) woven over and under itself, ten alternating crossings, turning slowly; the bass widens it, a drop flares it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.155;   // the knot spans radius ~2.6

    let flare = 0, spin = 0;
    if (d && d.age < 2 * beat) {
      const k = d.age / (2 * beat);
      flare = Math.sin(Math.PI * Math.min(1, k));
      spin = Math.pow(1 - k, 2);
    }

    const { xs, ys, crossings } = knotLocal();
    const turn = t * (0.10 + 0.25 * c.mid) + spin * 3.0;
    const cosT = Math.cos(turn), sinT = Math.sin(turn);

    const bandW = Math.max(3, Math.min(w, h) * 0.030) * (0.8 + 0.9 * c.low) * (1 + 0.6 * flare);
    const strike = Math.pow(1 - c.phase, 2);
    const glow = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;
    const alpha = Math.min(1, 0.55 + 0.35 * c.full + 0.3 * glow);

    // the band: one closed thick stroke, rotated into place
    ctx.globalCompositeOperation = "lighter";
    ctx.strokeStyle = `rgba(255,251,244,${alpha})`;
    ctx.lineWidth = bandW;
    ctx.lineJoin = "round";
    ctx.lineCap = "round";
    ctx.beginPath();
    for (let i = 0; i <= N; i++) {
      const k = i % N;
      const x = xs[k] * cosT - ys[k] * sinT;
      const y = xs[k] * sinT + ys[k] * cosT;
      i === 0 ? ctx.moveTo(cx + x * S, cy + y * S) : ctx.lineTo(cx + x * S, cy + y * S);
    }
    ctx.closePath();
    ctx.stroke();

    // gaps in the under-strand, over-strand stays unbroken
    for (const [lx, ly, ux, uy, ox, oy] of crossings) {
      const px = lx * cosT - ly * sinT, py = lx * sinT + ly * cosT;
      const rux = ux * cosT - uy * sinT, ruy = ux * sinT + uy * cosT;
      const rox = ox * cosT - oy * sinT, roy = ox * sinT + oy * cosT;
      const gx = cx + px * S, gy = cy + py * S;
      const gap = bandW + 3;
      ctx.globalCompositeOperation = "destination-out";
      ctx.strokeStyle = "rgba(0,0,0,1)";
      ctx.lineWidth = gap;
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(gx - rux * gap * 1.5, gy - ruy * gap * 1.5);
      ctx.lineTo(gx + rux * gap * 1.5, gy + ruy * gap * 1.5);
      ctx.stroke();
      ctx.globalCompositeOperation = "lighter";
      ctx.strokeStyle = `rgba(255,252,248,${alpha})`;
      ctx.lineWidth = bandW;
      ctx.beginPath();
      ctx.moveTo(gx - rox * gap * 1.2, gy - roy * gap * 1.2);
      ctx.lineTo(gx + rox * gap * 1.2, gy + roy * gap * 1.2);
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
