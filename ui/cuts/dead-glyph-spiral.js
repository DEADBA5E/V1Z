// dead-glyph-spiral — the golden rectangle, squared forever, and its spiral.
//
// A golden rectangle peels off a square and leaves a smaller golden rectangle;
// do it forever and the squares run in to one point, the pole, and the
// quarter-circles struck in the squares run together into the golden spiral.
// Here the construction never settles: the eye dives toward the pole with the
// lows, every beat brightens the arcs, and a drop throws the eye back out to
// the outermost square to dive again. Light on nothing: only the construction
// lines and the spiral are drawn.

const TAU = Math.PI * 2, PHI = (1 + Math.sqrt(5)) / 2;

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

// The golden-rectangle peel, built once at unit scale: a PHI x 1 rectangle,
// squares peeled left, top, right, bottom in turn, each carrying the quarter
// circle that chains into the golden spiral. The arc in each square is centred
// at the corner that touches the square before, turning always the same way.
const LEVELS = 9;
const SQUARES = (() => {
  const side = ["L", "T", "R", "B"];
  const centres = { L: [1, 1], T: [0, 1], R: [0, 0], B: [1, 0] };
  const starts = { L: Math.PI, T: Math.PI / 2, R: 0, B: -Math.PI / 2 };
  const sweep = { L: false, T: true, R: true, B: true };   // canvas `counterclockwise`
  const out = [];
  let x0 = 0, y0 = 0, W = PHI, H = 1;
  for (let k = 0; k < LEVELS; k++) {
    const s = Math.min(W, H);
    const sd = side[k % 4];
    let sx, sy;
    if (sd === "L") { sx = x0; sy = y0; x0 += s; W -= s; }
    else if (sd === "T") { sx = x0; sy = y0; y0 += s; H -= s; }
    else if (sd === "R") { sx = x0 + W - s; sy = y0; W -= s; }
    else { sx = x0; sy = y0 + H - s; H -= s; }
    const [fx, fy] = centres[sd];
    let a0 = starts[sd], a1 = a0 - Math.PI / 2;
    if (sd === "L") a1 = a0 + Math.PI / 2;
    out.push({ sx, sy, s, cx: sx + fx * s, cy: sy + fy * s, a0, a1, ccw: sweep[sd] });
  }
  // the pole: the fixed point the squares shrink toward (the last squares' mean)
  let px = 0, py = 0;
  for (const q of out.slice(-4)) { px += q.sx + q.s / 2; py += q.sy + q.s / 2; }
  return { squares: out, pole: [px / 4, py / 4] };
})();

export default {
  name: "dead-glyph-spiral",
  about: "the golden rectangle squared forever into its spiral; the lows dive the eye toward the pole, each beat brightens the arcs, a drop throws the eye back out",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h / 2;
    const rot = t * 0.10 + 0.4 * c.mid * Math.sin(t * 0.21);
    const strike = Math.pow(1 - c.phase, 3);
    const ink = Math.min(1, 0.42 + 0.55 * c.full);

    // the dive: sink toward the pole with the lows; a drop throws the eye out
    let zoom = 1 + 0.8 * Math.min(1.6, Math.max(0, Math.sin(t * (0.10 + 0.25 * c.low)) ** 2 * 2));
    if (d && d.age < 2 * beat) zoom *= 1 - 0.55 * Math.pow(1 - d.age / (2 * beat), 2);
    const unit = Math.min(w, h) * 0.34 * zoom;

    const [px, py] = SQUARES.pole;
    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(rot);
    ctx.scale(unit, unit);
    ctx.translate(-px, -py);

    // the squares, faint construction lines
    ctx.beginPath();
    for (const q of SQUARES.squares) ctx.rect(q.sx, q.sy, q.s, q.s);
    ctx.strokeStyle = `rgba(255,248,238,${0.13 * ink})`;
    ctx.lineWidth = 0.0045;
    ctx.stroke();

    // the spiral: one arc per square, chained, brightening on the beat
    ctx.beginPath();
    for (const q of SQUARES.squares) {
      ctx.moveTo(q.cx + Math.cos(q.a0) * q.s, q.cy + Math.sin(q.a0) * q.s);
      ctx.arc(q.cx, q.cy, q.s, q.a0, q.a1, q.ccw);
    }
    ctx.strokeStyle = `rgba(255,250,242,${Math.min(1, (0.42 + 0.18 * strike) * ink)})`;
    ctx.lineWidth = 0.010 * (1 + 0.4 * strike);
    ctx.stroke();

    ctx.restore();

    // the pole: a bright seed at the construction's heart, ringing on the beat
    const pr = Math.max(1.2, unit * 0.008) * (1 + 0.7 * strike);
    const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, pr * 5);
    g.addColorStop(0, `rgba(255,253,248,${0.45 + 0.5 * strike})`);
    g.addColorStop(1, "rgba(255,244,228,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(cx, cy, pr * 5, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
