// dead-bio-cilia — a field of cilia beating in the metachronal rhythm: rows of
// short hairs, each whipping through a fast power stroke and a slow recovery
// stroke, and each a little out of phase with the one beside it so a wave of
// bending travels along the row the way it travels down a paramecium or the
// lining of a windpipe. The wave rides the beat — the power stroke lands on
// every kick — and its wavelength follows the mids. On a drop the whole field
// stops metachronising and whips as one, a single synchronised sweep. Light on
// nothing: only the hairs sit over MilkDrop.

function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, u = Math.max(0, Math.min(e.full.length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-bio-cilia",
  about: "cilia beating in the metachronal rhythm: a wave of power strokes travels down each row on the beat; on a drop the whole field whips as one",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beatLen = 60 / r.bpm;
    const d = lastDrop(r, t);
    const dropSync = d && d.age < beatLen * 1.5;

    const rows = 5, cols = 48;
    const stepX = w / (cols + 1);
    const rowH = h / (rows + 1);
    const L = Math.min(w, h) * 0.085;
    // the metachronal wavelength; on a drop it becomes infinite (all in step)
    const lambda = dropSync ? 1e9 : w * (0.16 + 0.22 * c.mid);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";
    // a wavy epithelial surface the cilia stand on
    ctx.strokeStyle = "rgba(255,255,252,0.16)";
    ctx.lineWidth = 0.9;
    ctx.beginPath();
    for (let row = 0; row < rows; row++) {
      for (let x = 0; x <= w; x += 6) {
        const y = (row + 0.5) * rowH + Math.sin(x * 0.011 + row * 1.4) * rowH * 0.18;
        if (x === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
    }
    ctx.stroke();

    ctx.strokeStyle = "rgba(255,255,252,0.64)";
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    for (let row = 0; row < rows; row++) {
      for (let col = 0; col < cols; col++) {
        const x = (col + 0.5) * stepX;
        const y = (row + 0.5) * rowH + Math.sin(x * 0.011 + row * 1.4) * rowH * 0.18;
        const phase = ((t / beatLen) + x / lambda + row * 0.18) % 1;
        // the asymmetric ciliary beat: a fast power stroke, a slow recovery
        let ang;
        if (phase < 0.22) { const u = phase / 0.22; ang = 0.85 - 1.5 * (1 - (1 - u) * (1 - u)); }
        else { const u = (phase - 0.22) / 0.78; ang = -0.65 + 1.5 * u * u * (3 - 2 * u); }
        const tipX = x + Math.sin(ang) * L;
        const tipY = y - Math.cos(ang) * L;
        const ctrlX = x + Math.sin(ang * 0.45) * L * 0.55;
        const ctrlY = y - Math.cos(ang * 0.45) * L * 0.55;
        ctx.moveTo(x, y);
        ctx.quadraticCurveTo(ctrlX, ctrlY, tipX, tipY);
      }
    }
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
