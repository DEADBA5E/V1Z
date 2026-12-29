// dead-laser-chladni-hex — a hexagonal plate's three-wave standing modes.
//
// A hexagonal plate rings in standing modes built from three plane waves at
// 120°, the symmetry of the hexagon itself; their sum makes the sand gather
// on a lattice of hexagonal nodal cells, and a scanned beam plays those
// lines. The bass sets the lattice's pitch, the mids step it between its
// families, and the highs drift the waves' phase so the lattice slides and
// shimmers. The kick re-fires the beam's head, and a drop turns the whole
// plate a sixth of a turn. The lattice steps on the bar and the phase drifts
// with time, so the figure turns over in silence. Light on nothing: only the
// nodal lattice, the hexagon rim and the dwelling head are drawn.

const TAU = Math.PI * 2;
const SQ3 = Math.sqrt(3);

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

// A point is inside a flat-top regular hexagon of circumradius 1.
function insideHex(x, y) {
  return Math.abs(y) <= 1 && Math.abs(y + x / SQ3) <= 1 && Math.abs(y - x / SQ3) <= 1;
}

// March a field over [-1,1]^2 and return zero-crossing segments in those
// coordinates; keep() drops the segments outside the plate.
function nodalSegments(f, N, keep) {
  const grid = new Float32Array((N + 1) * (N + 1));
  for (let iy = 0; iy <= N; iy++) {
    const y = (iy / N) * 2 - 1;
    for (let ix = 0; ix <= N; ix++) grid[iy * (N + 1) + ix] = f((ix / N) * 2 - 1, y);
  }
  const segs = [];
  const cell = 2 / N;
  const push = (x0, y0, x1, y1) => { if (keep((x0 + x1) / 2, (y0 + y1) / 2)) segs.push([x0, y0, x1, y1]); };
  for (let iy = 0; iy <= N; iy++) {
    const y = (iy / N) * 2 - 1;
    for (let ix = 1; ix <= N; ix++) {
      const pv = grid[iy * (N + 1) + ix - 1], v = grid[iy * (N + 1) + ix];
      if ((pv < 0) !== (v < 0)) {
        const x0 = ((ix - 1) / N) * 2 - 1, x1 = (ix / N) * 2 - 1;
        const x = x0 + (x1 - x0) * (Math.abs(pv) / (Math.abs(pv) + Math.abs(v)));
        push(x - cell * 0.5, y, x + cell * 0.5, y);
      }
    }
  }
  for (let ix = 0; ix <= N; ix++) {
    const x = (ix / N) * 2 - 1;
    for (let iy = 1; iy <= N; iy++) {
      const pv = grid[(iy - 1) * (N + 1) + ix], v = grid[iy * (N + 1) + ix];
      if ((pv < 0) !== (v < 0)) {
        const y0 = ((iy - 1) / N) * 2 - 1, y1 = (iy / N) * 2 - 1;
        const y = y0 + (y1 - y0) * (Math.abs(pv) / (Math.abs(pv) + Math.abs(v)));
        push(x, y - cell * 0.5, x, y + cell * 0.5);
      }
    }
  }
  return segs;
}

export default {
  name: "dead-laser-chladni-hex",
  about: "a hexagonal plate's three-wave standing modes: the bass sets the lattice pitch, the mids step its family, the highs drift its phase; the drop turns the plate a sixth of a turn",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const barLen = beat * 4;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the lattice pitch steps on the bar and with the bass; the phase drifts
    // with time and the highs; the drop turns the plate a sixth of a turn
    const band = 1 + ((Math.floor(t / barLen) + Math.round(c.low * 2)) % 4);
    const k = Math.PI * (0.9 + band * 0.4 + c.high * 0.35);
    const ph = t * (0.4 + 0.8 * c.mid) + c.high * 2 * Math.sin(t * 0.9);
    let rot = t * 0.1 + c.mid * 0.5 * Math.sin(t * 0.6);
    if (d && d.age < barLen) rot += (Math.PI / 3) * (1 - Math.cos(Math.PI * Math.min(1, d.age / barLen)));

    const cosR = Math.cos(rot), sinR = Math.sin(rot);
    const f = (x, y) => {
      const u = x * cosR - y * sinR, v = x * sinR + y * cosR;
      const p1 = k * u + ph;
      const p2 = k * (-0.5 * u + 0.5 * SQ3 * v) + ph * 0.5;
      const p3 = k * (-0.5 * u - 0.5 * SQ3 * v) - ph * 0.5;
      return Math.cos(p1) + Math.cos(p2) + Math.cos(p3);
    };
    const keep = (x, y) => insideHex(x * cosR - y * sinR, x * sinR + y * cosR);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.44;
    const N = 88;
    const segs = nodalSegments(f, N, keep)
      .map(([x0, y0, x1, y1]) => [cx + x0 * S, cy + y0 * S, cx + x1 * S, cy + y1 * S]);
    const cell = (S * 2) / N;

    const ink = Math.min(1, 0.4 + 0.6 * c.full);
    const alpha = Math.min(1, (0.5 + 0.5 * c.full) * (0.6 + 0.4 * strike));
    for (const [lw, a, col] of [[cell * 2.6, alpha * 0.18, "255,240,224"], [cell * 1.1, alpha * 0.85, "255,251,244"]]) {
      ctx.beginPath();
      for (const [x0, y0, x1, y1] of segs) { ctx.moveTo(x0, y0); ctx.lineTo(x1, y1); }
      ctx.strokeStyle = `rgba(${col},${a})`;
      ctx.lineWidth = lw;
      ctx.lineCap = "round";
      ctx.stroke();
    }
    ctx.lineCap = "butt";

    // the hexagon rim, drawn bright
    ctx.beginPath();
    for (let kk = 0; kk <= 6; kk++) {
      const a = (kk / 6) * TAU;
      const x = Math.cos(a), y = Math.sin(a);
      if (kk === 0) ctx.moveTo(cx + x * S, cy + y * S); else ctx.lineTo(cx + x * S, cy + y * S);
    }
    ctx.strokeStyle = `rgba(255,249,240,${Math.min(1, (0.35 + 0.5 * c.low) * (0.6 + 0.4 * strike))})`;
    ctx.lineWidth = Math.max(0.9, 1.4 + 2 * strike);
    ctx.stroke();

    // the beam's bright head, dwelling on the lattice
    const uu = (t * (0.5 + c.full)) % 1;
    const ha = uu * TAU;
    const hx = cx + S * 0.6 * Math.cos(ha + rot);
    const hy = cy + S * 0.6 * Math.sin(ha + rot);
    const pr = Math.max(2, 3 * (1 + strike));
    const g = ctx.createRadialGradient(hx, hy, 0, hx, hy, pr * 6);
    g.addColorStop(0, `rgba(255,253,250,${0.6 + 0.35 * strike})`);
    g.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(hx, hy, pr * 6, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
