// dead-glyph-tetractys — the tetractys: ten points in four rows, the Pythagorean oath.
//
// One, two, three, four — ten points in a triangle, the sum of the first four
// numbers, "the fountain and root of ever-flowing nature". Here the ten are
// drawn as the geometer's compass marks, joined into the triangle and its nine
// small triangles. The rows answer the bands: the base row keeps the bass, the
// mids the middle rows, the apex the highs; every beat a pulse runs up the
// triangle from base to apex; a drop floods the whole figure at once, the ten
// flaring together. Light on nothing: only the points and their joins are drawn.

const TAU = Math.PI * 2;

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

// the ten points: row 0 (apex) is one point, row 3 (base) is four. In units of
// the row spacing, apex up.
function tetractys(s) {
  const pts = [];
  const rowH = s * Math.sqrt(3) / 2;
  for (let row = 0; row < 4; row++) {
    for (let k = 0; k <= row; k++) {
      pts.push({ row, x: (k - row / 2) * s, y: row * rowH, band: row });
    }
  }
  return pts;
}

// the figure's joins: every nearest-neighbour pair (distance s, the row spacing)
function joins(pts, s) {
  const out = [];
  for (let i = 0; i < pts.length; i++) {
    for (let j = i + 1; j < pts.length; j++) {
      const dx = pts[i].x - pts[j].x, dy = pts[i].y - pts[j].y;
      if (Math.abs(Math.hypot(dx, dy) - s) < s * 0.02) out.push([i, j]);
    }
  }
  return out;
}

export default {
  name: "dead-glyph-tetractys",
  about: "the tetractys: ten points in four rows, the Pythagorean fountain; the rows keep the bands, the beat runs up the triangle, a drop floods all ten at once",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const ink = Math.min(1, 0.42 + 0.5 * c.full);
    const strike = Math.pow(1 - c.phase, 3);
    // the figure stands apex-up and steady; it breathes but does not turn
    const s = Math.min(w, h) * 0.22 * (1 + 0.04 * Math.sin(t * 0.8) * (0.4 + 0.6 * c.low));
    const rot = 0.06 * c.mid * Math.sin(t * 0.21);   // a gentle sway, not a spin

    const pts = tetractys(s);
    const edges = joins(pts, s);
    const ca = Math.cos(rot), sa = Math.sin(rot);
    // centre the figure: its centroid is at (0, mean y); shift so it sits centred
    const meanY = pts.reduce((a, p) => a + p.y, 0) / pts.length;
    const P = (p) => {
      const x = p.x, y = p.y - meanY;
      return [cx + x * ca - y * sa, cy + x * sa + y * ca];
    };

    // a drop floods the whole figure
    let flood = 0;
    if (d && d.age < 3 * beat) flood = Math.pow(1 - d.age / (3 * beat), 2);

    // the joins, drawn as the geometer's faint construction lines
    ctx.beginPath();
    for (const [i, j] of edges) {
      const a = P(pts[i]), b = P(pts[j]);
      ctx.moveTo(a[0], a[1]);
      ctx.lineTo(b[0], b[1]);
    }
    ctx.strokeStyle = `rgba(255,248,238,${(0.28 + 0.20 * flood) * ink})`;
    ctx.lineWidth = Math.max(0.7, s * 0.012);
    ctx.stroke();

    // the ten points: each row reads its band (apex highs ... base lows), and
    // the beat sends a pulse up the rows
    const bands = [c.high, c.mid, c.mid, c.low];
    for (const p of pts) {
      const [x, y] = P(p);
      // the pulse: a wave that starts at the base on the beat and runs to the apex
      const rowFromBase = 3 - p.row;
      const pulse = Math.max(0, 1 - Math.abs(c.phase * 4 - rowFromBase) * 1.6);
      const band = bands[p.row];
      const a = Math.min(1, (0.45 + 0.4 * band + 0.45 * pulse * strike + 0.5 * flood) * ink);
      const pr = Math.max(1.5, s * 0.055) * (1 + 0.4 * band + 0.7 * pulse * strike + 0.7 * flood);
      const g = ctx.createRadialGradient(x, y, 0, x, y, pr * 2.2);
      g.addColorStop(0, `rgba(255,252,246,${a})`);
      g.addColorStop(0.4, `rgba(255,248,238,${a * 0.5})`);
      g.addColorStop(1, "rgba(255,244,228,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(x, y, pr * 2.2, 0, TAU); ctx.fill();
      // the point's hard core
      ctx.fillStyle = `rgba(255,253,248,${Math.min(1, a + 0.2)})`;
      ctx.beginPath(); ctx.arc(x, y, pr * 0.35, 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
