// dead-frame-strings — the four edges of the frame are strings, and the
// music plays them.
//
// Each edge is a string fixed at the corners. A pluck at position p starts
// the string's modes with the plucked-string spectrum — the nth harmonic
// carries sin(nπp)/n², the triangle's own series — and each mode rings down
// at its own rate, the highs dying first, exactly as a real string's
// brightness decays. The string's fundamental is tuned to the track: its
// period is two beats, so the frame sings in time. The displacement stays
// inside the rim band; the scene is untouched.
//
// On the music: each beat plucks one edge — the lows the bottom, the mids
// the sides, the highs the top — at a position walking the golden ratio down
// the string, with the band's own strength. A drop strikes all four strings
// at their centres at once: the frame's one chord.

const TAU = Math.PI * 2;
const MODES = 8;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  let lo = 0, hi = beats.length;
  while (lo < hi) { const m = (lo + hi) >> 1; if (beats[m] <= t) lo = m + 1; else hi = m; }
  const b = lo - 1;
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz;
  const at = (tt) => {
    const u = Math.max(0, Math.min(e.full.length - 1, tt * hz));
    const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
    return (arr) => arr[i] + (arr[j] - arr[i]) * f;
  };
  return { beat: b, phase, low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let n = -1, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

// the plucks sounding at time t: derived, not kept, so any t works
function plucks(r, t) {
  const out = [];
  const beatLen = 60 / r.bpm;
  const ringT = 3.0;                       // a pluck is audible this long
  const first = Math.max(0, Math.floor((t - ringT) / beatLen) - 1);
  for (let b = first; b * beatLen <= t; b++) {
    const bt = r.beats[b];
    if (bt === undefined || t - bt > ringT) continue;
    // the edge by the bands' balance at that beat: 0 bottom, 1 right, 2 top, 3 left
    const a = clock(r, bt);
    let edge;
    const m = Math.max(a.low, a.mid, a.high);
    if (m === a.low) edge = 0;
    else if (m === a.high) edge = 2;
    else edge = b % 2 ? 1 : 3;
    const p = (b * 0.61803398875) % 1;      // the golden walk of the pluck point
    const amp = 0.35 + 0.65 * (edge === 0 ? a.low : edge === 2 ? a.high : a.mid);
    out.push({ t: bt, edge, p, amp });
  }
  const d = lastDrop(r, t);
  if (d && d.age < ringT) {
    for (let edge = 0; edge < 4; edge++) out.push({ t: d.t, edge, p: 0.5, amp: 1.6 });
  }
  return out;
}

export default {
  name: "dead-frame-strings",
  about: "the frame's four edges as plucked strings: the triangle-wave spectrum sin(nπp)/n², highs dying first, tuned to the track; each beat plucks an edge, a drop strikes the chord",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const mn = Math.min(w, h);
    const beatLen = 60 / r.bpm;
    const ins = mn * 0.045;                  // the strings' rest line
    const A0 = mn * 0.030;                   // the loudest displacement
    const w1 = TAU / (2 * beatLen);          // the fundamental: a period of two beats

    ctx.clearRect(0, 0, w, h);

    const pl = plucks(r, t);
    const NPT = 56;

    // the four edges: rest line and displaced string
    // edge 0: bottom (y = h-ins), runs left to right; 1: right, top to bottom;
    // 2: top, right to left; 3: left, bottom to top. Displacement is inward.
    const edges = [
      { x0: ins, y0: h - ins, dx: (w - 2 * ins), dy: 0, nx: 0, ny: -1 },
      { x0: w - ins, y0: ins, dx: 0, dy: (h - 2 * ins), nx: -1, ny: 0 },
      { x0: w - ins, y0: ins, dx: -(w - 2 * ins), dy: 0, nx: 0, ny: 1 },
      { x0: ins, y0: h - ins, dx: 0, dy: -(h - 2 * ins), nx: 1, ny: 0 },
    ];

    // the rest lines
    ctx.strokeStyle = "rgba(255,248,240,0.14)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (const e of edges) {
      ctx.moveTo(e.x0, e.y0);
      ctx.lineTo(e.x0 + e.dx, e.y0 + e.dy);
    }
    ctx.stroke();

    const strike = Math.pow(1 - c.phase, 2);

    for (let e = 0; e < 4; e++) {
      const E = edges[e];
      // modal coefficients for this edge, summed over its sounding plucks
      const coef = new Float32Array(MODES + 1);
      let live = 0;
      for (const pk of pl) {
        if (pk.edge !== e) continue;
        const age = t - pk.t;
        for (let n = 1; n <= MODES; n++) {
          const env = Math.exp(-age * (0.9 + 0.45 * n));
          if (env < 0.004) continue;
          coef[n] += pk.amp * (Math.sin(n * Math.PI * pk.p) / (n * n)) * env * Math.cos(n * w1 * age);
        }
        live = Math.max(live, pk.amp * Math.exp(-age * 1.2));
      }
      const hot = Math.min(1, live);
      // the string
      ctx.strokeStyle = `rgba(255,251,244,${0.34 + 0.5 * hot + 0.16 * strike * hot})`;
      ctx.lineWidth = 1.2 + 0.9 * hot;
      ctx.lineJoin = "round";
      ctx.beginPath();
      for (let i = 0; i <= NPT; i++) {
        const u = i / NPT;
        let y = 0;
        for (let n = 1; n <= MODES; n++) {
          const cn = coef[n];
          if (cn !== 0) y += cn * Math.sin(n * Math.PI * u);
        }
        y *= A0;
        const x = E.x0 + E.dx * u + E.nx * y, yy = E.y0 + E.dy * u + E.ny * y;
        i === 0 ? ctx.moveTo(x, yy) : ctx.lineTo(x, yy);
      }
      ctx.stroke();
      // the bridge pins at this string's corners, flashing as it is struck
      ctx.fillStyle = `rgba(255,255,250,${0.25 + 0.6 * hot})`;
      ctx.fillRect(E.x0 - 1.5, E.y0 - 1.5, 3, 3);
      ctx.fillRect(E.x0 + E.dx - 1.5, E.y0 + E.dy - 1.5, 3, 3);
    }
  },
};
