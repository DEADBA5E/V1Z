// dead-sky-fog — fog banks rolling in. Three strata of fog sit one behind the
// other and roll horizontally at different speeds, each bank's upper edge a
// slow sum of long waves so it curls like advection fog instead of a straight
// line. The lows roll the near bank, the mids the middle, the highs the far,
// and a drop surges all three up and lets them settle.

const LAYERS = [
  { base: 0.52, amp: 0.09, speed: 0.35, alpha: 0.42, oct: [0.0032, 0.0073, 0.0131] },
  { base: 0.68, amp: 0.07, speed: 0.22, alpha: 0.3, oct: [0.0026, 0.006, 0.0108] },
  { base: 0.84, amp: 0.05, speed: 0.12, alpha: 0.22, oct: [0.0021, 0.0049, 0.0086] },
];

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz;
  const at = (tt) => { const u = Math.max(0, Math.min(e.full.length - 1, tt * hz)); const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i; return (a) => a[i] + (a[j] - a[i]) * f; };
  return { beat: b, phase, bar, low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-sky-fog",
  about: "fog banks rolling in, three strata at three speeds with curling upper edges; the bands roll each bank, a drop surges all three up",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    let surge = 0;
    if (d && d.age < 2 * beat) surge = 0.16 * Math.pow(1 - d.age / (2 * beat), 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const NX = 90;
    const band = [c.low, c.mid, c.high];

    for (let li = 0; li < LAYERS.length; li++) {
      const L = LAYERS[li];
      const scroll = t * L.speed * (0.4 + 1.4 * band[li]) * w * 0.02;
      const lift = surge * (li + 1) * 0.5;
      const top = h * L.base - h * L.amp * 1.6 - h * 0.02 * li;

      const g = ctx.createLinearGradient(0, top - h * L.amp * 2, 0, h);
      g.addColorStop(0, "rgba(255,252,248,0)");
      g.addColorStop(1, `rgba(255,252,248,${L.alpha})`);
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.moveTo(0, h);
      ctx.lineTo(0, h * L.base);
      for (let i = 0; i <= NX; i++) {
        const x = (i / NX) * w;
        let y = h * L.base - lift * h * 0.3;
        for (let o = 0; o < L.oct.length; o++) {
          y += h * L.amp * Math.sin(x * L.oct[o] * 6 + scroll * (1 + o) + o * 2.1 + li * 1.7);
        }
        ctx.lineTo(x, y);
      }
      ctx.lineTo(w, h);
      ctx.closePath();
      ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
