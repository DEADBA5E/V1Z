// dead-meter-chladni — the nodal lines of a driven plate, drawn as light.
//
// Ernst Chladni's figures: where a square plate's eigenmode does not move, the
// sand gathers. The mode of a square plate at (x, y) in [0,1]² is
//   u(x,y) = cos(m·π·x)·cos(n·π·y) − cos(n·π·x)·cos(m·π·y)
// and its nodal set is u = 0. The cut draws that set as a bright thread over
// the scene, found by marching squares on a coarse grid. The music picks the
// mode: each bar the pair (m, n) steps to the next in a fixed tour, so the
// figure walks the plate's table of resonances in time with the track; inside
// a bar the two levels are nudged by the low and mid bands, so the figure
// breathes. A drop strikes the plate into a high mode for a bar, then it falls
// back. Light on nothing: only the nodal threads are drawn.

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
  const barPhase = bar < 0 ? 0 : Math.min(1, (t - bars[bar]) / ((bar + 1 < bars.length ? bars[bar + 1] : bars[bar] + len * (r.beats_per_bar || 4)) - bars[bar]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, bar, phase, barPhase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// The tour of modes: low figures a bar each, climbing as the track builds.
// (m, n) with m > n; the plate's own ones, small first.
const TOUR = [
  [2, 1], [3, 1], [3, 2], [4, 1], [4, 3], [5, 2], [5, 4], [6, 1],
  [6, 5], [7, 2], [7, 4], [8, 3], [8, 5], [9, 2], [9, 4], [10, 3],
];

const GW = 72, GH = 40; // the marching grid
const field = new Float32Array(GW * GH);

export default {
  name: "dead-meter-chladni",
  about: "Chladni figures: the nodal lines of a square plate's eigenmode drawn as light; each bar walks the mode tour, the bands bend the figure, a drop strikes a high mode",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;

    // the mode: one step of the tour a bar; a drop strikes a high one for a bar
    let k = Math.max(0, c.bar) % TOUR.length;
    let strike = 0;
    if (d && d.age < beatLen) {
      k = TOUR.length - 1 - (Math.floor(d.age / beatLen) % 4);
      strike = Math.pow(1 - d.age / beatLen, 2);
    }
    const [m0, n0] = TOUR[k];
    // the bands bend the two levels, so the figure breathes inside its bar
    const m = m0 + 0.35 * (c.low - 0.5), n = n0 + 0.35 * (c.mid - 0.5);

    ctx.clearRect(0, 0, w, h);

    // the plate fills the frame's short side, centred
    const S = Math.min(w, h) * 0.94;
    const ox = (w - S) / 2, oy = (h - S) / 2;

    // the field u(x, y) on the grid
    const mm = m * Math.PI, nn = n * Math.PI;
    for (let gy = 0; gy < GH; gy++) {
      const y = gy / (GH - 1);
      const cmy = Math.cos(mm * y), cny = Math.cos(nn * y);
      for (let gx = 0; gx < GW; gx++) {
        const x = gx / (GW - 1);
        field[gy * GW + gx] = Math.cos(mm * x) * cny - Math.cos(nn * x) * cmy;
      }
    }

    // marching squares: one path for every crossing segment, drawn together
    ctx.globalCompositeOperation = "lighter";
    const alpha = 0.55 + 0.3 * c.full + 0.35 * strike;
    ctx.strokeStyle = `rgba(255,250,240,${Math.min(1, alpha)})`;
    ctx.lineWidth = Math.max(0.7, (1.1 + 2.4 * c.high) * (S / 540));
    ctx.beginPath();
    const cw = S / (GW - 1), ch = S / (GH - 1);
    for (let gy = 0; gy < GH - 1; gy++) {
      for (let gx = 0; gx < GW - 1; gx++) {
        const a = field[gy * GW + gx], b = field[gy * GW + gx + 1];
        const cc = field[(gy + 1) * GW + gx + 1], dd = field[(gy + 1) * GW + gx];
        let code = 0;
        if (a > 0) code |= 8; if (b > 0) code |= 4; if (cc > 0) code |= 2; if (dd > 0) code |= 1;
        if (code === 0 || code === 15) continue;
        const X = ox + gx * cw, Y = oy + gy * ch;
        // the four edge crossings, linearly interpolated
        const top = [(x) => X + x * cw, (x) => Y], right = [() => X + cw, (x) => Y + x * ch];
        const bot = [(x) => X + x * cw, (x) => Y + ch], left = [() => X, (x) => Y + x * ch];
        const fT = a / (a - b), fR = b / (b - cc), fB = dd / (dd - cc), fL = a / (a - dd);
        const seg = (p, q) => { ctx.moveTo(p[0], p[1]); ctx.lineTo(q[0], q[1]); };
        const T = [top[0](fT), top[1](fT)], R = [right[0](fR), right[1](fR)], B = [bot[0](fB), bot[1](fB)], L = [left[0](fL), left[1](fL)];
        // ambiguous cases 5 and 10 take the saddle's sign
        switch (code) {
          case 1: case 14: seg(L, B); break;
          case 2: case 13: seg(B, R); break;
          case 3: case 12: seg(L, R); break;
          case 4: case 11: seg(T, R); break;
          case 6: case 9: seg(T, B); break;
          case 7: case 8: seg(L, T); break;
          case 5: (a + b + cc + dd > 0) ? (seg(L, T), seg(B, R)) : (seg(L, B), seg(T, R)); break;
          case 10: (a + b + cc + dd > 0) ? (seg(T, R), seg(L, B)) : (seg(L, T), seg(B, R)); break;
        }
      }
    }
    ctx.stroke();

    // the plate's edge, faint, and its rim bright on the beat
    ctx.globalCompositeOperation = "source-over";
    ctx.strokeStyle = `rgba(255,246,232,${0.14 + 0.1 * c.full})`;
    ctx.lineWidth = Math.max(0.8, S / 540);
    ctx.strokeRect(ox, oy, S, S);
    ctx.strokeStyle = `rgba(255,255,250,${0.4 * Math.pow(1 - c.phase, 2) + 0.3 * strike})`;
    ctx.strokeRect(ox, oy, S, S);
  },
};
