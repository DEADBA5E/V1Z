// dead-nodal-pipe — an organ pipe's air column, its pressure standing wave
// drawn as light.
//
// In a pipe the air slides back and forth along the tube and the pressure
// stands in waves: an open pipe holds p(x) = sin(nπx/L), pressure nodes at
// both ends and n−1 inside; a stopped pipe holds p(x) = cos((2n−1)πx/(2L)),
// a pressure antinode at the stopped end and only the odd harmonics. Drawn
// here is that pressure, glowing where the air is squeezed and dark at the
// nodes that never move, inside the faint tube. The bass picks the harmonic,
// the mids the pressure, and a drop stops the far end — the pipe flips from
// the even and odd harmonics to the odd ones alone. Light on nothing.

const TAU = Math.PI * 2;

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

export default {
  name: "dead-nodal-pipe",
  about: "an organ pipe's pressure standing wave: glowing where the air is squeezed, dark at its nodes; the bass picks the harmonic, a drop stops the far end and leaves only the odd ones",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const x0 = w * 0.08, x1 = w * 0.92;
    const L = x1 - x0;
    const cy = h * 0.5;
    const H = h * 0.20;

    // the harmonic from the bass; a drop stops the left end
    const n = Math.max(1, Math.min(6, 1 + Math.round(c.low * 5)));
    const stopped = !!(d && d.age < beat * 2);
    const flash = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;

    // the spatial shape of the pressure, open or stopped
    const press = (x) => {
      const s = x / L;
      return stopped ? Math.cos((2 * n - 1) * Math.PI * s / 2) : Math.sin(n * Math.PI * s);
    };

    const omega = TAU * (r.bpm / 60) * 0.4 * n;
    const amp = H * (0.5 + 0.42 * c.mid) * (1 + flash);
    const env = Math.min(1, 0.5 + 0.5 * c.full + 0.4 * flash);
    const osc = Math.cos(omega * t);

    // the pressure curve, filled to the axis
    const S = 120;
    ctx.beginPath();
    for (let i = 0; i <= S; i++) {
      const x = x0 + (i / S) * L;
      const y = cy - press(x) * amp * osc;
      if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.lineTo(x1, cy); ctx.lineTo(x0, cy); ctx.closePath();
    ctx.fillStyle = `rgba(255,250,242,${0.24 * env})`;
    ctx.fill();

    // the bright pressure curve
    ctx.beginPath();
    for (let i = 0; i <= S; i++) {
      const x = x0 + (i / S) * L;
      const y = cy - press(x) * amp * osc;
      if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = `rgba(255,250,242,${0.85 * env})`;
    ctx.lineWidth = 2.2;
    ctx.lineCap = "round";
    ctx.stroke();

    // the tube walls
    ctx.strokeStyle = `rgba(255,246,232,${0.34 + 0.16 * c.full})`;
    ctx.lineWidth = 1.8;
    ctx.beginPath();
    ctx.moveTo(x0, cy - H); ctx.lineTo(x1, cy - H);
    ctx.moveTo(x0, cy + H); ctx.lineTo(x1, cy + H);
    ctx.stroke();
    // the left end: stopped by a cap, else open
    ctx.strokeStyle = `rgba(255,246,232,${stopped ? 0.5 + 0.3 * c.full : 0.22 + 0.1 * c.full})`;
    ctx.lineWidth = 1.8;
    ctx.beginPath();
    if (stopped) { ctx.moveTo(x0, cy - H); ctx.lineTo(x0, cy + H); }
    else { ctx.moveTo(x0, cy - H * 0.5); ctx.lineTo(x0, cy + H * 0.5); }
    ctx.stroke();

    // the pressure nodes, pinned and dim
    const nodeX = [];
    if (stopped) for (let j = 0; j < n; j++) nodeX.push(x0 + L * (1 + 2 * j) / (2 * n - 1));
    else for (let j = 0; j <= n; j++) nodeX.push(x0 + L * j / n);
    ctx.fillStyle = `rgba(255,255,250,${0.4 + 0.3 * strike})`;
    ctx.beginPath();
    for (const x of nodeX) {
      if (x > x0 + 1 && x < x1 - 1) { ctx.moveTo(x + 1.8, cy); ctx.arc(x, cy, 1.8, 0, TAU); }
    }
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
