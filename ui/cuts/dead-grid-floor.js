// dead-grid-floor — the floor rushing past: a perspective grid receding to a
// vanishing point on the horizon, its cross-lines sweeping toward you as the
// track flies forward.
//
// A camera at a fixed height looks level over a square grid of lines on the
// floor. A floor point at (X, 0, Z) ahead lands on the screen at
//   x = cx + f·X/Z ,  y = cy + f·cam/Z
// so lines of constant depth are horizontal and lines of constant X are the
// rays that meet at the vanishing point (cx, cy). The grid scrolls as the
// camera advances: the bass is the speed, so the cross-lines rush past faster
// as it swells. The kick brightens the line arriving at your feet; a drop
// surges the whole floor and streaks the rays. Light on nothing: only the
// grid's lines are drawn, brightest near you, dim at the horizon.

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  let lo = 0, hi = beats.length;
  while (lo < hi) { const m = (lo + hi) >> 1; if (beats[m] <= t) lo = m + 1; else hi = m; }
  const b = lo - 1;
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const C = 0.48;   // f·cam / h : sets how near the floor reaches
const ZN = 1.6, ZF = 24; // the visible depth, world units
const SPACE = 1.6;

export default {
  name: "dead-grid-floor",
  about: "the floor rushing past: a perspective grid receding to a vanishing point; the bass is the speed, the kick lights the line at your feet, a drop streaks the rays",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);
    const strike = Math.pow(1 - c.phase, 2);
    const dropSurge = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;

    const cx = w / 2, cy = h * 0.70;
    const K = C * h;              // f·cam in pixels
    const yOf = (Z) => cy + K / Z;
    const near = yOf(ZN);         // == h by construction
    const far = yOf(ZF);

    // the camera's advance: the bass is the speed, a drop surges it
    const v = 1.2 + 5.5 * c.low + 6 * dropSurge;
    const scroll = v * t;

    ctx.clearRect(0, 0, w, h);

    // the rays: constant X, straight from the vanishing point to the near edge
    ctx.globalCompositeOperation = "lighter";
    const N = 10; // 11 rays across the width
    ctx.beginPath();
    for (let i = 0; i <= N; i++) {
      const bx = (i / N) * w;
      ctx.moveTo(cx, cy);
      ctx.lineTo(bx, near);
    }
    ctx.strokeStyle = `rgba(255,246,236,${0.40 + 0.30 * c.full + 0.3 * dropSurge})`;
    ctx.lineWidth = 1.2;
    ctx.stroke();

    // the cross-lines: constant depth, sweeping toward you as the camera flies
    // the nearest few are the brightest, and the one at your feet fires on the beat
    const first = Math.max(1, Math.ceil((scroll + ZN) / SPACE));
    let pass = 0;
    for (let k = first; k < first + 22; k++) {
      const Z = k * SPACE - scroll;
      if (Z > ZF) break;
      const y = yOf(Z);
      if (y > h + 1) continue;
      const nearness = (1 / Z - 1 / ZF) / (1 / ZN - 1 / ZF);
      // the line at your feet is the one with the smallest Z in view
      const isFoot = pass === 0;
      const a = (0.34 + 0.52 * nearness) * (1 + 0.25 * c.full) + (isFoot ? 0.5 * strike + 0.4 * dropSurge : 0);
      ctx.strokeStyle = `rgba(255,250,244,${Math.min(1, a)})`;
      ctx.lineWidth = 1 + (isFoot ? 0.8 * strike : 0);
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
      ctx.stroke();
      pass++;
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
