// dead-glyph-matron — Metatron's cube, constructed by compass and rule.
//
// The fruit of life's thirteen circles, then the straightedge: every centre
// joined to every other, so the five Platonic solids hide in one figure. The
// drawing breathes with the lows and turns slowly with the mids; every beat a
// sharp flash down the lines as the compass bites; a drop re-inks the figure
// in a stroke that sweeps out from the heart and back. Light on nothing: the
// scene shows through everywhere the ink is not.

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
  let out = null, n = -1;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { out = m; n++; } }
  return out && { ...out, age: t - out.t, n };
}

// the thirteen centres of the fruit of life, in units of one circle's radius
function centres() {
  const pts = [[0, 0]];
  for (let k = 0; k < 6; k++) pts.push([Math.cos(k * TAU / 6 - Math.PI / 2), Math.sin(k * TAU / 6 - Math.PI / 2)]);
  for (let k = 0; k < 6; k++) pts.push([2 * Math.cos(k * TAU / 6 - Math.PI / 2), 2 * Math.sin(k * TAU / 6 - Math.PI / 2)]);
  return pts;
}
const PTS = centres();
// every pair joined: the lines of the cube
const LINES = [];
for (let i = 0; i < PTS.length; i++) for (let j = i + 1; j < PTS.length; j++) LINES.push([i, j]);
// a centre-out order for the re-inking stroke, by each line's midpoint radius
const ORDER = LINES.map(([i, j], k) => {
  const mx = (PTS[i][0] + PTS[j][0]) / 2, my = (PTS[i][1] + PTS[j][1]) / 2;
  return [Math.hypot(mx, my), k];
}).sort((a, b) => a[0] - b[0]).map((x) => x[1]);

export default {
  name: "dead-glyph-matron",
  about: "Metatron's cube drawn by compass and rule: thirteen circles and every line between them; it breathes with the bass, flashes on the beat, a drop re-inks it from the heart",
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

    // breathing scale on the lows, a slow turn on the mids
    const breathe = 1 + 0.045 * Math.sin(t * 0.9) * (0.35 + 0.65 * c.low);
    const rad = Math.min(w, h) * 0.16 * breathe;
    const rot = 0.04 * t + 0.25 * c.mid * Math.sin(t * 0.23);

    const strike = Math.pow(1 - c.phase, 3);            // the beat's bite
    const ink = Math.min(1, 0.42 + 0.5 * c.full);       // the figure's ground brightness

    // a drop re-inks the whole figure, centre out and back, over four beats
    let sweep = 2;
    if (d && d.age < 4 * beat) sweep = (d.age / (4 * beat)) * 2;

    const px = PTS.map(([x, y]) => {
      const ca = Math.cos(rot), sa = Math.sin(rot);
      return [cx + (x * ca - y * sa) * rad, cy + (x * sa + y * ca) * rad];
    });

    // the circles of the fruit of life, faint
    ctx.beginPath();
    for (const [x, y] of px) { ctx.moveTo(x + rad, y); ctx.arc(x, y, rad, 0, TAU); }
    ctx.strokeStyle = `rgba(255,248,238,${0.16 * ink})`;
    ctx.lineWidth = Math.max(0.7, rad * 0.022);
    ctx.stroke();

    // the lines, in the re-inking order so the sweep passes along them
    const n = ORDER.length;
    for (let s = 0; s < n; s++) {
      const [i, j] = LINES[ORDER[s]];
      const at = (s / n) * 2;                    // 0..2 centre out and back
      const on = sweep >= 2 ? 1 : Math.max(0, Math.min(1, (sweep - at) * 14));
      if (on <= 0) continue;
      const a = (0.30 + 0.38 * strike) * ink * on;
      if (a < 0.01) continue;
      ctx.beginPath();
      ctx.moveTo(px[i][0], px[i][1]);
      ctx.lineTo(px[j][0], px[j][1]);
      ctx.strokeStyle = `rgba(255,250,242,${a})`;
      ctx.lineWidth = Math.max(0.6, rad * 0.014 * (1 + 0.8 * strike));
      ctx.stroke();
    }

    // the thirteen centres as small bright nodes, the heart brightest
    for (let k = 0; k < px.length; k++) {
      const heart = k === 0 ? 1.6 : 1;
      const a = Math.min(1, (0.35 + 0.45 * strike) * ink * heart);
      const rr = Math.max(1, rad * 0.035 * heart * (1 + 0.5 * strike));
      const g = ctx.createRadialGradient(px[k][0], px[k][1], 0, px[k][0], px[k][1], rr * 3);
      g.addColorStop(0, `rgba(255,252,248,${a})`);
      g.addColorStop(1, "rgba(255,244,228,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(px[k][0], px[k][1], rr * 3, 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
