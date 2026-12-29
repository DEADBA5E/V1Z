// dead-flash-astroid — the astroid, the curve a ladder traces as it slides
// down a wall: every position of the ladder is a line tangent to the same
// four-cusped star, and the star is their envelope. The full astroid holds the
// middle; in one corner a ladder slides and its ghost positions fan across the
// wall. Every beat the ladder flashes and the star flares, and a drop throws
// the ladder hard against the floor. Light on nothing, so the scene shows
// through inside the star.

const TAU = Math.PI * 2;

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
  name: "dead-flash-astroid",
  about: "the astroid, the envelope of a ladder sliding down a wall: the four-cusped star holds the middle while a ladder slides in the corner, each beat flashing both",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;
    const cx = w * 0.5, cy = h * 0.5;
    const a = Math.min(w, h) * 0.34;

    const hit = 0.14 + 0.86 * Math.exp(-c.phase * 1.7);
    let dropKick = 0;
    if (d && d.age < beatLen) dropKick = Math.exp(-d.age / (0.3 * beatLen));

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    // the full astroid, faint always, flaring on the beat
    ctx.beginPath();
    const S = 130;
    for (let q = 0; q <= S; q++) {
      const th = (q / S) * TAU;
      const x = cx + a * Math.cos(th) ** 3;
      const y = cy + a * Math.sin(th) ** 3;
      if (q === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.closePath();
    const base = 0.12 + 0.65 * hit + 0.4 * dropKick;
    ctx.strokeStyle = `rgba(255,250,240,${0.14 * base})`;
    ctx.lineWidth = 5;
    ctx.stroke();
    ctx.strokeStyle = `rgba(255,255,250,${0.9 * base})`;
    ctx.lineWidth = 1.5;
    ctx.stroke();

    // the ladder sliding down its wall in the bottom-right corner
    const floorY = cy + a, wallX = cx + a;
    // the wall and the floor, faint
    ctx.strokeStyle = "rgba(255,250,240,0.06)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(wallX, cy); ctx.lineTo(wallX, floorY);
    ctx.moveTo(cx, floorY); ctx.lineTo(wallX, floorY);
    ctx.stroke();

    // the ladder slides down and is lifted again; the beat gives it a kick
    const slide = 0.5 + 0.5 * Math.sin(t * 0.5);
    let phi = 0.18 + slide * (1.38 - 0.18) - 0.5 * hit;
    phi = Math.max(0.12, Math.min(1.45, phi));
    const chord = (p, alpha, lw) => {
      const fx = wallX - a * Math.cos(p), fy = floorY;
      const wx2 = wallX, wy2 = floorY - a * Math.sin(p);
      ctx.strokeStyle = `rgba(255,252,246,${alpha})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      ctx.moveTo(fx, fy); ctx.lineTo(wx2, wy2);
      ctx.stroke();
    };
    for (let k = -3; k <= 3; k++) {
      const p = Math.max(0.12, Math.min(1.45, phi + k * 0.16));
      const fade = Math.exp(-Math.abs(k) * 0.55);
      chord(p, 0.5 * hit * fade + 0.06, k === 0 ? 1.8 : 1);
    }
    // the bright current ladder
    chord(phi, 0.95 * Math.max(hit, dropKick), 2.2);

    ctx.globalCompositeOperation = "source-over";
  },
};
