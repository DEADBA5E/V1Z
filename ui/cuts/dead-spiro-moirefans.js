// dead-spiro-moirefans — two line fans turned through each other.
//
// Two fans of equally spaced straight lines sit on the same centre, one turned
// a little against the other. When the fans fall into line there are n bright
// spokes; as the angle between them opens to π/n the spokes part into 2n and
// then run back together — the moiré is that slow windmill breathing, the
// beat of the two angular gratings, and it lives entirely in where the lines
// cross, no line ever moving of its own. Here the bass sets the fan's pitch
// (how many lines), the mids turn the two fans against each other, the highs
// carry the brightness, and a drop snaps the fans wide apart for a beat and
// lets them fall back. Light on nothing: thin rays over the scene, brightest
// where the two fans overlap.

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

function lastOf(r, t, kind) {
  let n = -1, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (!kind || m.kind === kind) { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

export default {
  name: "dead-spiro-moirefans",
  about: "two line fans turned through each other: the spokes part from n to 2n and fall back as the fans breathe; the bass sets the pitch, the mids turn them, a drop snaps them wide",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const drop = lastOf(r, t, "drop");
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) / 2;
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const n = 18 + Math.round(30 * c.low);        // the fan's pitch, opened by bass
    // the two fans turn against each other: a slow sweep through the moiré
    const rel = (TAU / (2 * n)) * (0.5 + 0.5 * Math.sin(t * (0.5 + 0.9 * c.mid)) + 0.3 * c.mid);
    // a drop snaps them wide for a beat
    let snap = 0;
    if (drop && drop.age < beat) snap = (TAU / (2 * n)) * 0.9 * Math.pow(1 - drop.age / beat, 2);
    const phi = rel + snap;
    const base = 0.10 + 0.16 * c.high;            // the highs carry the brightness
    const pulse = Math.pow(1 - c.phase, 2);

    ctx.lineCap = "round";

    // an open hub keeps the fan from reading as a solid sunburst
    const r0 = S * 0.16;
    // one path carries both fans: each ray from the hub's rim to the frame's
    ctx.globalCompositeOperation = "lighter";
    ctx.strokeStyle = `rgba(255,253,248,${base + 0.14 * pulse})`;
    ctx.lineWidth = 0.8;
    ctx.beginPath();
    for (let k = 0; k < n; k++) {
      const a1 = (k / n) * TAU;
      const a2 = a1 + phi;
      ctx.moveTo(cx + r0 * Math.cos(a1), cy + r0 * Math.sin(a1));
      ctx.lineTo(cx + S * Math.cos(a1), cy + S * Math.sin(a1));
      ctx.moveTo(cx + r0 * Math.cos(a2), cy + r0 * Math.sin(a2));
      ctx.lineTo(cx + S * Math.cos(a2), cy + S * Math.sin(a2));
    }
    ctx.stroke();

    // the overlap spokes (where the fans pass) glow on the beat
    if (pulse > 0.01) {
      ctx.strokeStyle = `rgba(255,255,250,${0.4 * pulse})`;
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      for (let k = 0; k < n; k++) {
        const a1 = (k / n) * TAU;
        ctx.moveTo(cx + r0 * Math.cos(a1), cy + r0 * Math.sin(a1));
        ctx.lineTo(cx + S * Math.cos(a1), cy + S * Math.sin(a1));
      }
      ctx.stroke();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
