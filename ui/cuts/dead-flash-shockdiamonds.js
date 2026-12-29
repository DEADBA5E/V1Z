// dead-flash-shockdiamonds — the shock diamonds of a supersonic jet: where an
// underexpanded plume over-expands and recompresses, a train of bright rhombi
// stands in the exhaust, one after another, each a standing wave. Here the
// plume points up and the diamonds light from the nozzle outward on every
// beat, a pulse running down the train; the fuller the track the wider the
// cells, and a drop lights the whole plume at once. Light on nothing, so the
// scene shows through around the diamonds.

const N = 7;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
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

export default {
  name: "dead-flash-shockdiamonds",
  about: "the shock diamonds of a supersonic jet, a train of standing waves in the plume; each beat lights them from the nozzle out, a drop lights the whole plume",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;

    const cx = w * 0.5;
    const spacing = 0.8 + 0.45 * c.full;
    const halfH = (h * 0.72 / N) * 0.42 * spacing;
    let dropBurst = 0;
    if (d && d.age < beatLen) dropBurst = Math.exp(-d.age / (0.35 * beatLen));

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    for (let k = 0; k < N; k++) {
      const yk = h * (0.88 - ((k + 0.5) / N) * 0.78);
      const halfW = w * 0.065 * (1 + 0.55 * (k / N)) * (0.75 + 0.5 * c.full);
      // a pulse runs down the train from the nozzle across each beat
      const del = c.phase - (k / N) * 0.5;
      let on = 0.30;
      if (del >= 0) on = 0.30 + 0.70 * Math.exp(-del * 2.0);
      if (dropBurst > 0) on = Math.max(on, dropBurst * (1 - 0.5 * k / N));

      // a faint body
      ctx.fillStyle = `rgba(255,250,240,${0.06 * on})`;
      ctx.beginPath();
      ctx.moveTo(cx, yk - halfH); ctx.lineTo(cx + halfW, yk);
      ctx.lineTo(cx, yk + halfH); ctx.lineTo(cx - halfW, yk);
      ctx.closePath(); ctx.fill();

      // the diamond outline
      ctx.strokeStyle = `rgba(255,252,245,${0.45 * on})`;
      ctx.lineWidth = 1.1;
      ctx.beginPath();
      ctx.moveTo(cx, yk - halfH); ctx.lineTo(cx + halfW, yk);
      ctx.lineTo(cx, yk + halfH); ctx.lineTo(cx - halfW, yk);
      ctx.closePath(); ctx.stroke();

      // the bright Mach disk across its widest part
      ctx.strokeStyle = `rgba(255,255,250,${0.9 * on})`;
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      ctx.moveTo(cx - halfW * 0.82, yk); ctx.lineTo(cx + halfW * 0.82, yk);
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
