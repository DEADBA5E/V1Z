// dead-glitch-scan — a CRT raster losing its tracking.
//
// Thin horizontal scan lines fill the frame (the raster); one band of them slips
// sideways, wavy, as the vertical tracking fails. Every beat the slip kicks hard
// and the band widens; a drop throws the whole raster into a rolling tear. Light
// only: the scene shows between the lines.

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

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

export default {
  name: "dead-glitch-scan",
  about: "a CRT raster losing its tracking: scan lines fill the frame, one band slips sideways in a wave, every beat the slip kicks and every drop the raster tears",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 3);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineWidth = 1;

    const gap = 3.5;

    // the tracking band: drifts up and down, kicked toward a fresh spot on the beat
    const wob = Math.sin(t * 0.9 + 1.3);
    const bandY = h * (0.5 + 0.32 * wob) + (hash(c.beat * 3 + 1) - 0.5) * h * 0.5 * strike;
    let bandH = h * (0.10 + 0.16 * strike);
    if (d && d.age < beat * 2) bandH += h * 0.5 * (1 - d.age / (beat * 2));
    // the sideways slip, in pixels
    const amp = (5 + 22 * c.full) * (1 + 5 * strike) + (d && d.age < beat ? 70 * (1 - d.age / beat) : 0);

    // pass 1: the raster, every line at base brightness
    ctx.strokeStyle = "rgba(255,252,246,0.11)";
    ctx.beginPath();
    for (let y = 0.5; y < h; y += gap) { ctx.moveTo(0, y); ctx.lineTo(w, y); }
    ctx.stroke();

    // pass 2: the tracking band — these lines bow and wave as the tracking fails, brighter
    const y0 = Math.max(-bandH, bandY - bandH), y1 = Math.min(h + bandH, bandY + bandH);
    ctx.strokeStyle = "rgba(255,255,252,0.34)";
    ctx.lineWidth = 1.3;
    const segs = 44;
    ctx.beginPath();
    for (let y = y0; y < y1; y += gap) {
      const k = (y - bandY) / Math.max(1, bandH);
      const env = Math.max(0, 1 - k * k);
      const bow = amp * env;
      const ph = t * (2.2 + 7 * c.full) + k * 0.9;
      for (let i = 0; i <= segs; i++) {
        const x = (i / segs) * w;
        const yy = y + bow * Math.sin((i / segs) * Math.PI * (2 + 1.5 * env) + ph);
        if (i === 0) ctx.moveTo(x, yy); else ctx.lineTo(x, yy);
      }
    }
    ctx.stroke();

    // a couple of bright "break" lines at the band's edges, on the beat
    if (strike > 0.02) {
      ctx.strokeStyle = `rgba(255,255,250,${0.14 + 0.34 * strike})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(0, bandY + 0.5); ctx.lineTo(w, bandY + 0.5);
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
