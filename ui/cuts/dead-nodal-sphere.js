// dead-nodal-sphere — the nodal lines of a spherical harmonic, on a turning
// globe.
//
// A drum skinned over a sphere has eigenfunctions Y_l^m(θ,φ), the spherical
// harmonics: |m| great circles through the poles (where cos mφ = 0) and
// l−|m| latitude circles (where the associated Legendre polynomial P_l^m is
// zero) — those curves are where the sphere never moves. Drawn here as a globe
// whose bright meridians and parallels are those nodal lines, turning slowly
// with the track. The mids pick l, the bass m (the number of meridians); a
// drop jumps to a high l. Light on nothing.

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

// associated Legendre P_l^m(x), Condon–Shortley, by recurrence
function Plm(l, m, x) {
  let pmm = 1;
  const s = Math.sqrt(Math.max(0, 1 - x * x));
  for (let i = 1; i <= m; i++) pmm *= -(2 * i - 1) * s;
  if (l === m) return pmm;
  let pm1m = x * (2 * m + 1) * pmm;
  if (l === m + 1) return pm1m;
  let plm = 0;
  for (let ll = m + 2; ll <= l; ll++) {
    plm = ((2 * ll - 1) * x * pm1m - (ll + m - 1) * pmm) / (ll - m);
    pmm = pm1m; pm1m = plm;
  }
  return plm;
}

const zeroCache = new Map();
// the colatitudes θ where P_l^m(cos θ) = 0 — the nodal latitudes
function nodalLatitudes(l, m) {
  const key = l + "," + m;
  const hit = zeroCache.get(key);
  if (hit) return hit;
  const out = [];
  let prev = null, prevTh = 0;
  for (let i = 0; i <= 4000; i++) {
    const th = (Math.PI * i) / 4000;
    const v = Plm(l, m, Math.cos(th));
    if (prev !== null && v !== 0 && prev * v < 0) {
      let lo = prevTh, hi = th;
      for (let it = 0; it < 60; it++) {
        const mid = (lo + hi) / 2;
        if (Plm(l, m, Math.cos(mid)) * prev < 0) hi = mid; else lo = mid;
      }
      out.push((lo + hi) / 2);
    }
    prev = v; prevTh = th;
  }
  zeroCache.set(key, out);
  return out;
}

export default {
  name: "dead-nodal-sphere",
  about: "a globe whose bright meridians and parallels are the nodal lines of a spherical harmonic Y_l^m; the mids pick l, the bass the meridians m, the globe turns with the highs",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * 0.40;

    // the harmonic: l from the mids, m meridians from the bass; drop → high l
    let l = Math.max(1, Math.min(7, 1 + Math.round(c.mid * 6)));
    let m = Math.min(l, Math.round(c.low * l));
    let flash = 0;
    if (d && d.age < beat * 2) {
      l = 7; m = 4;
      flash = Math.pow(1 - d.age / (beat * 2), 2);
    }

    const yaw = t * 0.35 * (0.6 + 0.4 * c.high);
    const tilt = 0.85;
    const cosA = Math.cos(yaw), sinA = Math.sin(yaw);
    const cosB = Math.cos(tilt), sinB = Math.sin(tilt);
    const project = (x, y, z) => {
      const x1 = x * cosA - y * sinA;
      const y1 = x * sinA + y * cosA;
      const y2 = y1 * cosB - z * sinB;
      const z2 = y1 * sinB + z * cosB;
      return [cx + x1 * R, cy - y2 * R, z2];
    };

    // split a sampled curve into front and back polylines (hidden line)
    const front = [], back = [];
    const trace = (pts) => {
      let cur = null, seg = null;
      for (const p of pts) {
        const side = p[2] >= 0 ? front : back;
        if (cur !== side) { seg = []; side.push(seg); cur = side; }
        seg.push(p[0], p[1]);
      }
    };

    const lat = nodalLatitudes(l, m);
    for (let k = 0; k < m; k++) {
      const phi = (Math.PI / m) * (k + 0.5);
      const cphi = Math.cos(phi), sphi = Math.sin(phi);
      const pts = [];
      for (let i = 0; i <= 96; i++) {
        const s = (i / 96) * TAU;
        pts.push(project(Math.sin(s) * cphi, Math.sin(s) * sphi, Math.cos(s)));
      }
      trace(pts);
    }
    for (const th0 of lat) {
      const st = Math.sin(th0), ct = Math.cos(th0);
      const pts = [];
      for (let i = 0; i <= 96; i++) {
        const s = (i / 96) * TAU;
        pts.push(project(st * Math.cos(s), st * Math.sin(s), ct));
      }
      trace(pts);
    }

    // a faint graticule (the equator and the prime meridian) so the globe
    // always reads as a sphere, whatever the harmonic
    const grFront = [], grBack = [];
    const traceG = (pts) => {
      let cur = null, seg = null;
      for (const p of pts) {
        const side = p[2] >= 0 ? grFront : grBack;
        if (cur !== side) { seg = []; side.push(seg); cur = side; }
        seg.push(p[0], p[1]);
      }
    };
    {
      const eq = [];
      for (let i = 0; i <= 96; i++) { const s = (i / 96) * TAU; eq.push(project(Math.cos(s), Math.sin(s), 0)); }
      traceG(eq);
      const pm = [];
      for (let i = 0; i <= 96; i++) { const s = (i / 96) * TAU; pm.push(project(Math.sin(s), 0, Math.cos(s))); }
      traceG(pm);
    }

    const strokePolylines = (polys, a, lw) => {
      if (!polys.length) return;
      ctx.beginPath();
      for (const seg of polys) {
        ctx.moveTo(seg[0], seg[1]);
        for (let i = 2; i < seg.length; i += 2) ctx.lineTo(seg[i], seg[i + 1]);
      }
      ctx.strokeStyle = `rgba(255,250,242,${a})`;
      ctx.lineWidth = lw;
      ctx.lineCap = "round";
      ctx.stroke();
    };

    const alpha = Math.min(1, 0.5 + 0.5 * c.full + 0.4 * flash);
    strokePolylines(grBack, 0.06 * alpha, 1.4);
    strokePolylines(grFront, 0.09 * alpha, 1.4);
    strokePolylines(back, 0.12 * alpha, 2.6);
    strokePolylines(front, 0.85 * alpha, 1.2);

    // the globe's silhouette
    ctx.strokeStyle = `rgba(255,246,232,${0.18 + 0.12 * c.full + 0.3 * flash + 0.25 * strike})`;
    ctx.lineWidth = 1.4;
    ctx.beginPath(); ctx.arc(cx, cy, R, 0, TAU); ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
