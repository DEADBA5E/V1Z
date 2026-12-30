// dead-glitch-bars — the SMPTE colour bars, broadcast test signal, breaking up.
//
// The seven 75% bars are drawn by their true luma (white through blue, the step
// ramp a colour-bar monitor shows in grey), so the droid's palette tints each
// step to its own colour. The strip shears sideways with the mids, rolls with
// the lows, and every beat the bars jump; a drop scrambles the ramp into a
// broken staircase. Light on nothing, the scene shows around and between the
// bars.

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

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

// the seven SMPTE 75% bars by their Rec.709 luma (white through blue)
const LUMA = [0.750, 0.696, 0.591, 0.536, 0.214, 0.159, 0.054];

export default {
  name: "dead-glitch-bars",
  about: "the SMPTE colour bars as a luma ramp breaking up: the strip shears with the mids, rolls with the lows, every beat the bars jump, a drop scrambles the staircase",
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

    // the strip sits in the upper two thirds, rolling slowly with the lows
    const stripH = h * 0.52;
    const roll = h * 0.08 * Math.sin(t * (0.4 + 1.1 * c.low));
    const y0 = h * 0.10 + roll;
    const bw = w / 7;

    // shear: the mids skew the strip sideways; a drop slams it over and back
    let shear = 0.06 + 0.34 * c.mid * Math.sin(t * 0.8 + 1.0);
    if (d && d.age < beat) shear += 0.9 * (1 - d.age / beat) * (hash(c.bar) > 0.5 ? 1 : -1);

    ctx.save();
    ctx.translate(0, y0);
    ctx.transform(1, 0, shear, 1, 0, 0);

    for (let k = 0; k < 7; k++) {
      // each bar jumps sideways a little on the beat, and a drop scrambles its height
      const jump = (hash(k * 7 + c.beat) - 0.5) * w * 0.06 * strike;
      let hh = 1;
      if (d && d.age < beat * 1.5) hh = 0.4 + 0.6 * hash(k * 13 + c.bar);
      const alpha = LUMA[k] * 0.58;
      ctx.fillStyle = `rgba(255,252,246,${alpha.toFixed(3)})`;
      ctx.fillRect(k * bw + jump, 0, bw - 2, stripH * hh);
    }
    ctx.restore();

    // the lower reference strip: three small blocks, dim, glitching with the highs
    const ly = y0 + stripH + h * 0.03;
    const blocks = [0.40, 0.16, 0.30];
    for (let k = 0; k < 3; k++) {
      const jx = (hash(k * 3 + c.beat * 5) - 0.5) * w * 0.12 * (0.3 + strike);
      const alpha = blocks[k] * (0.4 + 0.5 * c.high);
      ctx.fillStyle = `rgba(255,250,244,${alpha.toFixed(3)})`;
      ctx.fillRect(w * (0.18 + 0.25 * k) + jx, ly, w * 0.16, h * 0.05);
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
