// dead-glitch-sync — vertical hold gone: the frame rolls, sync pulse and all.
//
// A bright horizontal bar — the sync pulse — rolls down the frame over and over,
// dragging a few faint raster lines after it, the way a picture tumbles when the
// vertical hold lets go. The lows drive the roll; every beat it stumbles, and a
// drop sends it into a fast tumble of several bars before it locks again. Light
// on nothing.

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
  name: "dead-glitch-sync",
  about: "vertical hold gone: a bright sync pulse rolls down the frame dragging faint raster after it, the lows drive it, a drop tumbles it fast before it locks",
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

    // the roll: fractions of the frame a second, the lows and beat hurrying it
    const speed = h * (0.14 + 0.30 * c.low) * (1 + 2 * strike);
    let dropK = 0;
    if (d && d.age < beat * 1.5) dropK = 1 - d.age / (beat * 1.5);

    const bars = dropK > 0 ? 3 : 1;
    const bh = h * 0.13;
    for (let b = 0; b < bars; b++) {
      const off = b * h * 0.33;
      const y = ((t * (speed * (1 + 6 * dropK)) + off) % (h + bh)) - bh;

      // faint raster lines trailing above the pulse
      ctx.strokeStyle = "rgba(255,252,246,0.10)";
      ctx.lineWidth = 1;
      ctx.beginPath();
      for (let k = 1; k <= 5; k++) {
        const yy = y - k * h * 0.035;
        if (yy < 0 || yy > h) continue;
        ctx.moveTo(0, yy);
        ctx.lineTo(w, yy);
      }
      ctx.stroke();

      // the sync pulse itself: bright, soft-edged
      const g = ctx.createLinearGradient(0, y, 0, y + bh);
      const a = 0.42 + 0.2 * strike;
      g.addColorStop(0, "rgba(255,252,246,0)");
      g.addColorStop(0.5, `rgba(255,255,252,${a.toFixed(3)})`);
      g.addColorStop(1, "rgba(255,252,246,0)");
      ctx.fillStyle = g;
      ctx.fillRect(0, y, w, bh);
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
