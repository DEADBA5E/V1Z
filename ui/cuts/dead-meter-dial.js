// dead-meter-dial — three analog gauges, one per band, with peak-hold needles.
//
// The console meter bridge, drawn as light: three concentric arcs (bass
// outermost, then mids, then highs), each swept by a needle from zero at the
// left. The needle follows its band with a PPM's ballistics (fast attack, a
// true slow decay); a peak-hold tick stays where the needle got to and falls
// slower. Tick marks ring each dial; the beat lights the needle's tip; a drop
// pins all three to the stop for a moment and lets them fall back. Light on
// nothing: the dial's face is never drawn, only its light.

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

const TAU = Math.PI * 2;
// the dial's sweep: zero at lower-left (135°), clockwise over the top to full
// at lower-right (405°) — the analog meter's own 270°
const A0 = Math.PI * 0.75, SWEEP = Math.PI * 1.5;
const angle = (v) => A0 + SWEEP * Math.max(0, Math.min(1, v));

// the dials are drawn by hand, so their peak-holds live here
let last = -1;
const shown = [0, 0, 0];   // the needle's place: fast up, true down
const peak = [0, 0, 0];    // the held peak, falling slower

export default {
  name: "dead-meter-dial",
  about: "three analog gauges with peak-hold needles: bass, mids, highs as concentric swept arcs with true PPM ballistics, the beat lights the tip, a drop pins every needle to the stop",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const dt = last < 0 || t < last ? 1 / 60 : Math.min(0.25, t - last);
    last = t;

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2, cy = h * 0.56;
    const R = Math.min(w, h) * 0.46;
    const bands = [c.low, c.mid, c.high];
    const beatLen = 60 / r.bpm;
    // a drop pins the needles to the stop, then they fall back over a beat
    const pin = d && d.age < beatLen * 0.6 ? Math.pow(1 - d.age / (beatLen * 0.6), 2) : 0;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.globalCompositeOperation = "lighter";

    for (let k = 0; k < 3; k++) {
      const rad = R * (1 - k * 0.27);
      const v = bands[k];
      // PPM ballistics: fast attack, an honest exponential decay (~1.7 s to fall 20 dB)
      shown[k] = v > shown[k] ? shown[k] + (v - shown[k]) * Math.min(1, 18 * dt)
                              : shown[k] + (v - shown[k]) * Math.min(1, 2.2 * dt);
      const level = Math.min(1, shown[k] * 0.92 + pin);
      peak[k] = Math.max(v, peak[k] * Math.exp(-dt / 2.4));
      const pk = Math.min(1, peak[k] * 0.92 + pin);

      // the scale: ticks, a long one every fourth
      const TICKS = 24;
      ctx.strokeStyle = `rgba(255,246,232,${0.20 + 0.10 * c.full})`;
      ctx.lineWidth = Math.max(0.7, R / 300);
      ctx.beginPath();
      for (let i = 0; i <= TICKS; i++) {
        const a = angle(i / TICKS), big = i % 4 === 0;
        const r0 = rad - R * (big ? 0.075 : 0.04), r1 = rad + R * 0.008;
        ctx.moveTo(cx + r0 * Math.cos(a), cy + r0 * Math.sin(a));
        ctx.lineTo(cx + r1 * Math.cos(a), cy + r1 * Math.sin(a));
      }
      ctx.stroke();

      // the lit arc from zero up to the level — the meter's own glow
      const aEnd = angle(level);
      ctx.strokeStyle = `rgba(255,248,236,${0.38 + 0.45 * bands[k]})`;
      ctx.lineWidth = Math.max(1.8, R / 70);
      ctx.beginPath();
      ctx.arc(cx, cy, rad - R * 0.028, A0, aEnd, false);
      ctx.stroke();

      // the needle: from the hub out to the level, a bright line
      const nx = cx + (rad - R * 0.10) * Math.cos(aEnd), ny = cy + (rad - R * 0.10) * Math.sin(aEnd);
      ctx.strokeStyle = `rgba(255,255,252,${0.75 + 0.25 * bands[k]})`;
      ctx.lineWidth = Math.max(1.6, R / 120);
      ctx.beginPath();
      ctx.moveTo(cx + R * 0.04 * Math.cos(aEnd), cy + R * 0.04 * Math.sin(aEnd));
      ctx.lineTo(nx, ny);
      ctx.stroke();

      // the tip lamp: bright on the beat
      const g = ctx.createRadialGradient(nx, ny, 0, nx, ny, R * 0.045);
      g.addColorStop(0, `rgba(255,255,252,${(0.4 + 0.55 * strike) * (0.25 + 0.75 * bands[k])})`);
      g.addColorStop(1, "rgba(255,250,240,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(nx, ny, R * 0.045, 0, TAU); ctx.fill();

      // the peak-hold tick, falling slowly
      const pa = angle(pk);
      ctx.strokeStyle = `rgba(255,252,244,0.6)`;
      ctx.lineWidth = Math.max(1.2, R / 180);
      ctx.beginPath();
      ctx.moveTo(cx + (rad - R * 0.088) * Math.cos(pa), cy + (rad - R * 0.088) * Math.sin(pa));
      ctx.lineTo(cx + (rad + R * 0.012) * Math.cos(pa), cy + (rad + R * 0.012) * Math.sin(pa));
      ctx.stroke();
    }

    // the hub lamp is the full band
    const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, R * 0.06);
    g.addColorStop(0, `rgba(255,255,250,${0.30 + 0.5 * c.full})`);
    g.addColorStop(1, "rgba(255,250,240,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(cx, cy, R * 0.06, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
