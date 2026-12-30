// dead-tape-leader — the film leader countdown, its clock the track's.
//
// The Academy leader counts 8 down to 2 with a sweep hand that makes one
// revolution a second, and its number steps once a second. Here the sweep
// still turns one revolution a second — the leader's own clock — while the
// number steps once a bar, so the countdown counts the track's bars. The
// crosshair, the corner registration marks and the big circle are the
// leader's frame; a drop punches the countdown to 2 with an expanding ring.
// Light on nothing: the frame, the hand and the numeral, the scene showing
// through everything else.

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
  name: "dead-tape-leader",
  about: "the film leader countdown: a sweep hand turning one revolution a second while the numeral counts the track's bars from 8 down to 2; a drop punches it to 2 with an expanding ring",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * 0.4;

    // the frame: the big circle and its corner registration marks
    ctx.beginPath(); ctx.arc(cx, cy, R, 0, TAU);
    ctx.strokeStyle = "rgba(255,251,244,0.7)";
    ctx.lineWidth = 3;
    ctx.stroke();
    // the clock's seconds, faint around the dial
    ctx.beginPath();
    for (let s = 0; s < 60; s++) {
      const a = (s / 60) * TAU - Math.PI / 2;
      const big = s % 5 === 0;
      const r0 = R - (big ? 14 : 7), r1 = R - 4;
      ctx.moveTo(cx + r0 * Math.cos(a), cy + r0 * Math.sin(a));
      ctx.lineTo(cx + r1 * Math.cos(a), cy + r1 * Math.sin(a));
    }
    ctx.strokeStyle = "rgba(255,252,246,0.45)";
    ctx.lineWidth = 1.4;
    ctx.stroke();
    const mk = R * 0.06;
    for (const [sx, sy] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) {
      const bx = cx + sx * R * 1.06, by = cy + sy * R * 1.06;
      ctx.beginPath();
      ctx.moveTo(bx, by - mk); ctx.lineTo(bx, by + mk);
      ctx.moveTo(bx - mk, by); ctx.lineTo(bx + mk, by);
      ctx.strokeStyle = "rgba(255,252,246,0.5)";
      ctx.lineWidth = 1.2;
      ctx.stroke();
    }
    // the centre crosshair
    ctx.beginPath();
    ctx.moveTo(cx - R * 0.05, cy); ctx.lineTo(cx + R * 0.05, cy);
    ctx.moveTo(cx, cy - R * 0.05); ctx.lineTo(cx, cy + R * 0.05);
    ctx.strokeStyle = "rgba(255,252,246,0.4)";
    ctx.lineWidth = 1;
    ctx.stroke();

    // the sweep hand: one revolution a second, its tip a bright dot
    const sweep = (t % 1) * TAU - Math.PI / 2;
    const sx = cx + R * 0.94 * Math.cos(sweep), sy = cy + R * 0.94 * Math.sin(sweep);
    ctx.beginPath();
    ctx.moveTo(cx, cy);
    ctx.lineTo(sx, sy);
    ctx.strokeStyle = "rgba(255,253,248,0.9)";
    ctx.lineWidth = 3.5;
    ctx.stroke();
    ctx.beginPath(); ctx.arc(sx, sy, 6, 0, TAU);
    ctx.fillStyle = "rgba(255,254,250,0.95)";
    ctx.fill();

    // the numeral: 8 down to 2, one step a bar
    let n = 8 - (c.bar % 7);
    const dropPunch = d && d.age < 0.5 ? Math.pow(1 - d.age / 0.5, 2) : 0;
    if (d && d.age < 0.5) n = 2;
    ctx.font = `900 ${Math.round(R * 1.05)}px "DejaVu Sans", "Arial", sans-serif`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillStyle = `rgba(255,253,248,${0.82 + 0.18 * dropPunch})`;
    ctx.fillText(String(n), cx, cy + R * 0.03);

    // a drop: an expanding ring from the centre, the "2" punch
    if (d && d.age < 1) {
      const k = d.age;
      const rad = R * (0.2 + 1.5 * k);
      ctx.beginPath(); ctx.arc(cx, cy, rad, 0, TAU);
      ctx.strokeStyle = `rgba(255,253,250,${0.75 * Math.pow(1 - k, 2)})`;
      ctx.lineWidth = 1.2 + 6 * Math.pow(1 - k, 2);
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
