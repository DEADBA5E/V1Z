// dead-flash-soliton — a soliton of the Korteweg–de Vries equation: the one
// wave that keeps its shape forever because its steepening and its spreading
// cancel exactly. A taller soliton is narrower and travels faster, so the bass
// throws a quick, sharp hump and a quiet track a slow, broad one. One is
// launched on every beat and rides across the frame; a drop launches a tall
// one. Light on nothing, so only the humps sit over MilkDrop.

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
  name: "dead-flash-soliton",
  about: "a KdV soliton, the wave that keeps its shape: the bass throws a quick sharp hump, a quiet track a slow broad one, one launched each beat, a tall one at the drop",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;
    const baseY = h * 0.70;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const drawOne = (t0, A) => {
      const age = t - t0;
      const height = A * h * 0.40;
      const wp = w * 0.055 / Math.sqrt(A);
      // each soliton rides the frame in a little over two beats; a taller
      // one is a touch faster, the KdV relation
      const life = 2.2 * beatLen;
      const speed = (0.94 * w / life) * (0.85 + 0.3 * A);
      if (age < 0 || age > life) return;
      const xc = w * 0.06 + speed * age;
      let fade = 1;
      if (life - age < 0.4 * beatLen) fade = (life - age) / (0.4 * beatLen);

      const xw = 2.4 * wp, steps = 56;
      const g = ctx.createLinearGradient(0, baseY - height, 0, baseY);
      g.addColorStop(0, `rgba(255,255,250,${0.6 * fade})`);
      g.addColorStop(1, "rgba(255,250,240,0)");
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.moveTo(xc - xw, baseY);
      for (let q = 0; q <= steps; q++) {
        const x = xc - xw + (2 * xw * q) / steps;
        const ch = Math.cosh((x - xc) / wp);
        ctx.lineTo(x, baseY - height / (ch * ch));
      }
      ctx.lineTo(xc + xw, baseY);
      ctx.closePath();
      ctx.fill();

      // the bright crest
      ctx.beginPath();
      for (let q = 0; q <= steps; q++) {
        const x = xc - xw + (2 * xw * q) / steps;
        const ch = Math.cosh((x - xc) / wp);
        const y = baseY - height / (ch * ch);
        if (q === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.strokeStyle = `rgba(255,255,252,${0.9 * fade})`;
      ctx.lineWidth = 1.4;
      ctx.stroke();
    };

    const A = 0.35 + 0.65 * c.low;
    for (let b = Math.max(0, c.beat - 4); b <= c.beat; b++) drawOne(r.beats[b], A);
    if (d && d.age < beatLen) drawOne(d.t, 1);

    ctx.globalCompositeOperation = "source-over";
  },
};
