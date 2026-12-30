// dead-glitch-datamosh — P-frame corruption: the picture melts in macroblocks.
//
// The frame is a grid of macroblock rows, each block a translucent smear that
// shifts and stretches as its motion vector goes wrong. Blocks corrupt and heal
// at different times, so the melt creeps across the picture; every beat a few
// rows smear hard, and a drop melts the whole frame into long horizontal streaks
// that then knit back together. Light on nothing.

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

const ROWS = 18, COLS = 10;

export default {
  name: "dead-glitch-datamosh",
  about: "P-frame corruption: a grid of macroblocks that shift and stretch as their motion vectors fail, creeping and healing, a drop melting the frame into streaks",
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

    const rh = h / ROWS, cw = w / COLS;
    let dropK = 0;
    if (d && d.age < beat * 2) dropK = 1 - d.age / (beat * 2);

    // per-row drift: a slow motion vector, spiking on the beat for some rows
    for (let ry = 0; ry < ROWS; ry++) {
      const rowPhase = hash(ry * 3 + 1) * Math.PI * 2;
      let drift = Math.sin(t * 0.5 + rowPhase) * 0.5 + Math.sin(t * 1.3 + rowPhase * 2.7) * 0.3;
      drift *= 1 + 4 * strike + 6 * dropK;
      const smear = cw * (0.4 + 2.0 * Math.abs(drift)) * (1 + 4 * dropK);

      for (let cx = 0; cx < COLS; cx++) {
        // each block corrupts and heals on its own slow cycle, desynchronised;
        // sparse at rest so the scene shows between the melting blocks, a drop
        // corrupting nearly all of them at once
        const cp = hash(ry * 97 + cx * 13 + 1) * Math.PI * 2;
        const corr = Math.sin(t * 0.5 + cp);
        const threshold = 0.44 - 0.75 * dropK + 0.04 * strike;
        if (corr <= threshold) continue;
        const k = Math.min(1, (corr - threshold) / (1 - threshold));
        const alpha = 0.10 + 0.26 * k + 0.20 * dropK;
        const x0 = cx * cw + drift * cw * 1.4;
        ctx.fillStyle = `rgba(255,250,244,${alpha.toFixed(3)})`;
        ctx.fillRect(x0 - smear, ry * rh, cw + smear * 2, rh - 1);
      }
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
