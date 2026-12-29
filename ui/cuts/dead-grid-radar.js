// dead-grid-radar — a plan-position radar scope: range rings, spokes and a
// sweeping beam that paints targets.
//
// A PPI radar draws distance as radius and bearing as angle. The beam turns
// once a bar and every target it passes lights and then fades — the radar's
// afterglow — while the rings and spokes mark the grid it reads against. The
// bass is how bright the targets burn, the mids turn the beam faster, the
// highs sharpen the spokes. Each beat paints a new target at a fixed bearing
// and range; a drop paints a whole burst and rings the scope. Light on
// nothing: only the rings, spokes, beam and blips are drawn.

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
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

const TAU = Math.PI * 2;
const hash = (n) => { const x = Math.sin(n * 127.1) * 43758.5453; return x - Math.floor(x); };
const wrap = (a) => a - TAU * Math.floor(a / TAU);

export default {
  name: "dead-grid-radar",
  about: "a plan-position radar scope: the beam turns once a bar and paints targets as it passes; the bass is their brightness, each beat paints one, a drop bursts",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beat = 60 / r.bpm;
    const bar = beat * (r.beats_per_bar || 4);
    const d = lastDrop(r, t);
    const strike = Math.pow(1 - c.phase, 2);

    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * 0.47;
    const beam = wrap(TAU * ((t % bar) / bar) * (0.8 + 0.6 * c.mid) + TAU * 0.25);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // range rings and spokes, batched: the grid the beam reads against
    ctx.beginPath();
    for (let k = 1; k <= 4; k++) { ctx.moveTo(cx - R * k / 4, cy); ctx.arc(cx, cy, R * k / 4, 0, TAU); }
    for (let s = 0; s < 12; s++) {
      const th = s * TAU / 12;
      ctx.moveTo(cx, cy);
      ctx.lineTo(cx + R * Math.cos(th), cy + R * Math.sin(th));
    }
    ctx.strokeStyle = `rgba(255,248,240,${0.28 + 0.14 * c.full})`;
    ctx.lineWidth = 1;
    ctx.stroke();
    // the outer rim, brighter
    ctx.strokeStyle = `rgba(255,250,244,${0.35 + 0.2 * c.full})`;
    ctx.lineWidth = 1.3;
    ctx.beginPath(); ctx.arc(cx, cy, R, 0, TAU); ctx.stroke();

    // the beam's trailing afterglow: a soft wedge behind the sweep
    const beamW = 0.55 + 0.55 * c.high;
    const wedge = ctx.createRadialGradient(cx, cy, 0, cx, cy, R);
    wedge.addColorStop(0, `rgba(255,253,248,${0.16 + 0.10 * c.full})`);
    wedge.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = wedge;
    ctx.beginPath();
    ctx.moveTo(cx, cy);
    ctx.arc(cx, cy, R, beam - 0.5, beam);
    ctx.closePath();
    ctx.fill();

    // the bright sweep radius with a few fading trailing lines
    for (let k = 0; k < 5; k++) {
      const th = beam - k * 0.06;
      const a = (k === 0 ? 0.75 : 0.5 * Math.pow(0.55, k)) * (0.6 + 0.4 * c.full);
      ctx.strokeStyle = `rgba(255,252,244,${a})`;
      ctx.lineWidth = k === 0 ? 1.6 : 1;
      ctx.beginPath();
      ctx.moveTo(cx, cy);
      ctx.lineTo(cx + R * Math.cos(th), cy + R * Math.sin(th));
      ctx.stroke();
    }
    // a glow at the beam's head
    const hx = cx + R * Math.cos(beam), hy = cy + R * Math.sin(beam);
    const g = ctx.createRadialGradient(hx, hy, 0, hx, hy, R * 0.15);
    g.addColorStop(0, `rgba(255,253,248,${0.7 * (0.6 + 0.4 * c.full)})`);
    g.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(hx, hy, R * 0.15, 0, TAU); ctx.fill();

    // targets: one painted each beat, fixed bearing and range, afterglow fading
    const after = 2.2 * beat;
    const dropGlow = d && d.age < after ? Math.pow(1 - d.age / after, 2) : 0;
    for (let b = Math.max(0, c.beat - 7); b <= c.beat; b++) {
      const age = t - r.beats[b];
      if (age < 0 || age > after) continue;
      const th = hash(b * 3.7 + 1) * TAU;
      const rr = R * (0.22 + 0.72 * hash(b * 5.1 + 2));
      const seen = Math.min(1, Math.max(0, 1 - Math.abs(wrap(beam - th)) / (beamW * 0.6 + 0.25)));
      const a = Math.pow(1 - age / after, 1.5) * (0.35 + 0.65 * c.low) + seen * (0.5 + 0.5 * c.low);
      const bx = cx + rr * Math.cos(th), by = cy + rr * Math.sin(th);
      ctx.fillStyle = `rgba(255,253,248,${Math.min(1, a)})`;
      ctx.beginPath(); ctx.arc(bx, by, 3, 0, TAU); ctx.fill();
      if (seen > 0.55) {
        ctx.strokeStyle = `rgba(255,255,252,${0.5 * seen})`;
        ctx.lineWidth = 1;
        ctx.beginPath(); ctx.arc(bx, by, 5.5, 0, TAU); ctx.stroke();
      }
    }

    // a drop: a burst of six targets around the scope, and the rings flash
    if (d && d.age < after) {
      for (let s = 0; s < 6; s++) {
        const th = hash(d.bar * 7 + s) * TAU;
        const rr = R * (0.25 + 0.7 * hash(d.bar * 11 + s * 3));
        const a = dropGlow * (0.6 + 0.4 * c.low);
        ctx.fillStyle = `rgba(255,253,248,${a})`;
        ctx.beginPath(); ctx.arc(cx + rr * Math.cos(th), cy + rr * Math.sin(th), 3.2, 0, TAU); ctx.fill();
      }
      ctx.strokeStyle = `rgba(255,255,250,${0.5 * dropGlow})`;
      ctx.lineWidth = 1.5;
      ctx.beginPath(); ctx.arc(cx, cy, R, 0, TAU); ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
