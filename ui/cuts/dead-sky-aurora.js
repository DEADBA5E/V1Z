// dead-sky-aurora — aurora curtains. Each curtain is a sheet of charged air
// hanging down the magnetic field: a wavy lower edge and, inside it, vertical
// rays of uneven height, the whole curtain drifting slowly sideways. The highs
// set the rays' brightness, the mids the curtain's wave, the lows its drift,
// and a drop flares the curtains open and bright.

const CURTAINS = 4;
const RAYS = 34;

let seed = 0x9e3779b9;
function rand() {
  seed ^= seed << 13; seed >>>= 0; seed ^= seed >>> 17; seed ^= seed << 5; seed >>>= 0;
  return seed / 4294967296;
}
function rng(n) { seed = (0x9e3779b9 ^ (n * 2654435761)) >>> 0; }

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
  name: "dead-sky-aurora",
  about: "aurora curtains: sheets of charged air with vertical rays and a wavy lower edge, drifting down the magnetic field; the highs set the rays, the mids the wave, a drop flares them open",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    let flare = 0;
    if (d && d.age < 1.5 * beat) flare = Math.pow(1 - d.age / (1.5 * beat), 2);

    rng(0xa0a0a0a);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const drift = t * w * 0.012 * (0.3 + 1.2 * c.low);

    for (let ci = 0; ci < CURTAINS; ci++) {
      const phase = ci * 1.9 + t * (0.5 + 0.4 * ci);
      const cx = w * (0.18 + 0.21 * ci) + Math.sin(t * 0.12 + ci * 2.1) * w * 0.03;
      const width = w * (0.16 + 0.05 * Math.sin(t * 0.2 + ci));
      const baseY = h * (0.3 + 0.09 * ci) * (1 + 0.25 * flare);
      const amp = h * (0.07 + 0.08 * c.mid) * (1 + 0.7 * flare);
      const k = 0.016 + 0.004 * ci;

      // the soft sheet: filled from the top to the wavy lower edge
      const g = ctx.createLinearGradient(0, 0, 0, baseY + amp * 2);
      g.addColorStop(0, "rgba(255,252,248,0)");
      g.addColorStop(1, `rgba(255,252,248,${0.18 + 0.16 * c.full + 0.22 * flare})`);
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.moveTo(cx - width / 2, 0);
      for (let i = 0; i <= 40; i++) {
        const x = cx - width / 2 + (i / 40) * width;
        const y = baseY + amp * (0.6 * Math.sin(x * k + phase) + 0.4 * Math.sin(x * k * 2.3 - phase * 0.7 + 1.2));
        ctx.lineTo(x, y);
      }
      for (let i = 40; i >= 0; i--) {
        const x = cx - width / 2 + (i / 40) * width;
        ctx.lineTo(x, 0);
      }
      ctx.closePath();
      ctx.fill();

      // the rays: vertical lines of uneven height, brighter where the sheet is denser
      const bright = 0.3 + 0.6 * c.high + 0.3 * flare;
      ctx.strokeStyle = `rgba(255,255,253,${Math.min(0.9, bright)})`;
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      for (let j = 0; j < RAYS; j++) {
        const fx = (j + 0.5) / RAYS;
        const x = cx - width / 2 + fx * width;
        const rayAmp = 0.45 + 0.55 * rand();
        const y = baseY + amp * (0.6 * Math.sin(x * k + phase) + 0.4 * Math.sin(x * k * 2.3 - phase * 0.7 + 1.2)) * (0.4 + 0.6 * rayAmp);
        ctx.moveTo(x, 0);
        ctx.lineTo(x, Math.max(0, y));
      }
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
