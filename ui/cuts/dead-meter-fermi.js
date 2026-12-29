// dead-meter-fermi — the track's rhythm as a phase-space scatter.
//
// A measurement, not a picture: every beat drops one particle. Its place is
// the music's own phase space — across is where the beat fell in its bar (the
// downbeat at the left), up is the band mix at that instant (bass at the
// floor, highs at the top). The point burns bright and fades over a few bars,
// so over a track the scatter settles into the track's groove: four columns
// for a four-floor, a smear for a breakbeat, bass-heavy hanging low. A drop
// drops a burst of particles at once. Light on nothing: the scatter is all
// that is drawn, over a faint graticule of the bars.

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

// the band levels at a moment (for the scatter's memory of past beats)
function bandsAt(r, tt) {
  const e = r.energy, u = Math.max(0, Math.min(e.full.length - 1, tt * e.hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const l = (a) => a[i] + (a[j] - a[i]) * f;
  return [l(e.low), l(e.mid), l(e.high)];
}

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };
const TAU = Math.PI * 2;

export default {
  name: "dead-meter-fermi",
  about: "the track's rhythm as a phase-space scatter: each beat one particle — across is its place in the bar, up is the band mix — settling into the track's groove, a drop a burst",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;
    const bpb = r.beats_per_bar || 4;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the plot's frame
    const x0 = w * 0.16, x1 = w * 0.84, y0 = h * 0.82, y1 = h * 0.18;
    const X = (u) => x0 + u * (x1 - x0), Y = (v) => y0 + v * (y1 - y0);

    // the graticule: one faint upright per beat of the bar
    ctx.strokeStyle = `rgba(255,246,232,${0.16 + 0.07 * c.full})`;
    ctx.lineWidth = Math.max(0.7, h / 600);
    ctx.beginPath();
    for (let i = 0; i <= bpb; i++) {
      ctx.moveTo(X(i / bpb), y0); ctx.lineTo(X(i / bpb), y1);
    }
    ctx.moveTo(x0, y0); ctx.lineTo(x1, y0);
    ctx.moveTo(x0, Y(1 / 3)); ctx.lineTo(x1, Y(1 / 3));
    ctx.moveTo(x0, Y(2 / 3)); ctx.lineTo(x1, Y(2 / 3));
    ctx.stroke();

    // one particle a beat, over the last two dozen beats
    const BACK = 24;
    const first = Math.max(0, c.beat - BACK);
    for (let b = first; b <= c.beat; b++) {
      const bt = r.beats[b];
      const age = t - bt;
      const fade = Math.exp(-age / (6 * beatLen));
      if (fade < 0.02) continue;
      const inBar = b - (c.bar >= 0 ? r.bar_beat[Math.min(r.bar_beat.length - 1, Math.floor(b / bpb))] : 0);
      const u = ((b % bpb) + bpb) % bpb / bpb;
      const [low, mid, high] = bandsAt(r, bt);
      const mix = (0 * low + 1 * mid + 2 * high) / Math.max(1e-6, low + mid + high) / 2;
      const loud = Math.min(1, (low + mid + high) / 1.5);
      // a little jitter, so repeats pile into a column rather than a point
      const px = X(u + (hash(b * 3 + 1) - 0.5) * 0.02);
      const py = Y(mix + (hash(b * 3 + 2) - 0.5) * 0.03);
      const rad = (2.2 + 5.5 * loud) * (h / 540);
      const g = ctx.createRadialGradient(px, py, 0, px, py, rad * 3);
      g.addColorStop(0, `rgba(255,252,246,${Math.min(1, (0.6 + 0.4 * loud) * fade)})`);
      g.addColorStop(1, "rgba(255,248,236,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(px, py, rad * 3, 0, TAU); ctx.fill();
    }

    // the live beat: a bright pulse travelling to its place in the bar this beat
    const [low, mid, high] = [c.low, c.mid, c.high];
    const mix = (0 * low + 1 * mid + 2 * high) / Math.max(1e-6, low + mid + high) / 2;
    const u = (((c.beat % bpb) + bpb) % bpb) / bpb;
    const px = X(u), py = Y(mix);
    const strike = Math.pow(1 - c.phase, 2);
    const g2 = ctx.createRadialGradient(px, py, 0, px, py, (10 + 26 * strike) * (h / 540));
    g2.addColorStop(0, `rgba(255,255,252,${0.5 + 0.5 * strike})`);
    g2.addColorStop(1, "rgba(255,250,240,0)");
    ctx.fillStyle = g2;
    ctx.beginPath(); ctx.arc(px, py, (10 + 26 * strike) * (h / 540), 0, TAU); ctx.fill();

    // a drop: a burst of particles across the bar
    if (d && d.age < beatLen) {
      const k = d.age / beatLen;
      for (let i = 0; i < 14; i++) {
        const uu = hash(i * 7 + Math.floor(d.t));
        const vv = hash(i * 13 + Math.floor(d.t));
        const ex = X(uu) + (hash(i * 3) - 0.5) * w * 0.2 * k;
        const ey = Y(vv) + (hash(i * 5) - 0.5) * h * 0.2 * k;
        const a = (1 - k) * 0.7;
        ctx.fillStyle = `rgba(255,255,250,${a})`;
        ctx.beginPath(); ctx.arc(ex, ey, (1.5 + 3 * (1 - k)) * (h / 540), 0, TAU); ctx.fill();
      }
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
