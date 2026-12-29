// dead-frame-guilloche — the rose-engine border of a banknote, turning.
//
// Guilloché: a lathe with a rocking chuck weaves a line that crosses itself
// so the crossings, not the line, carry the pattern. Here the strip pattern
// of a border: three strands of one sine woven a third of a turn out of
// phase around a rounded frame, the weave travelling slowly. The corner is
// the lathe's own truth — the weave simply follows the frame's arc.
//
// On the music: the weave's amplitude is the mid band, the beat breathes it
// (the lathe leans in), each phrase re-counts the waves around the frame,
// and a drop lays the second turning over the first — the weave's first
// overtone, a shimmer of twice the count that fades over two bars.

const TAU = Math.PI * 2;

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

function lastOf(r, t, kind) {
  let n = -1, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (!kind || m.kind === kind) { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

// a rounded-rect path, sampled by arc length, with outward normals
function framePath(w, h, inset, rc, n) {
  // the perimeter: 4 straights + 4 quarter arcs
  const sw = w - 2 * inset - 2 * rc, sh = h - 2 * inset - 2 * rc, qa = (TAU / 4) * rc;
  const P = 2 * sw + 2 * sh + 4 * qa;
  const pts = [];
  for (let k = 0; k < n; k++) {
    let s = (k / n) * P;
    // walk the eight runs: top edge, TR arc, right edge, BR arc, bottom, BL arc, left, TL arc
    const runs = [
      { len: sw, f: (u) => [inset + rc + u, inset, 0, -1] },
      { len: qa, f: (u) => { const a = -TAU / 4 + u / rc; return [w - inset - rc + rc * Math.cos(a), inset + rc + rc * Math.sin(a), Math.cos(a), Math.sin(a)]; } },
      { len: sh, f: (u) => [w - inset, inset + rc + u, 1, 0] },
      { len: qa, f: (u) => { const a = u / rc; return [w - inset - rc + rc * Math.cos(a), h - inset - rc + rc * Math.sin(a), Math.cos(a), Math.sin(a)]; } },
      { len: sw, f: (u) => [w - inset - rc - u, h - inset, 0, 1] },
      { len: qa, f: (u) => { const a = TAU / 4 + u / rc; return [inset + rc + rc * Math.cos(a), h - inset - rc + rc * Math.sin(a), Math.cos(a), Math.sin(a)]; } },
      { len: sh, f: (u) => [inset, h - inset - rc - u, -1, 0] },
      { len: qa, f: (u) => { const a = TAU / 2 + u / rc; return [inset + rc + rc * Math.cos(a), inset + rc + rc * Math.sin(a), Math.cos(a), Math.sin(a)]; } },
    ];
    let x = 0, y = 0, nx = 0, ny = -1;
    for (const run of runs) {
      if (s <= run.len) { [x, y, nx, ny] = run.f(s); break; }
      s -= run.len;
    }
    pts.push(x, y, nx, ny);
  }
  return { pts, P, n };
}

let cache = null;

export default {
  name: "dead-frame-guilloche",
  about: "a rose-engine border: three strands of one sine woven around the frame, the weave travelling, the mids leaning the lathe, a drop laying the overtone over it",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beatLen = 60 / r.bpm;
    const phrase = lastOf(r, t, "phrase");
    const d = lastOf(r, t, "drop");

    ctx.clearRect(0, 0, w, h);

    const mn = Math.min(w, h);
    const inset = mn * 0.055, rc = mn * 0.10;
    if (!cache || cache.w !== w || cache.h !== h) {
      cache = { w, h, path: framePath(w, h, inset, rc, 720) };
    }
    const { pts, P, n } = cache.path;

    // the count of waves around the frame, re-counted each phrase
    const N = 21 + 3 * ((phrase ? phrase.n : 0) % 4);
    const amp = mn * 0.030 * (0.55 + 0.45 * c.mid);
    const breathe = 1 + 0.30 * Math.pow(1 - c.phase, 2);
    // the weave travels, slowly
    const drift = TAU * (t / (8 * beatLen));

    // the drop's overtone: twice the count, fading over two bars
    let over = 0;
    if (d && d.age < 2 * beatLen * 4) over = Math.exp(-d.age / beatLen);

    const strike = Math.pow(1 - c.phase, 2);
    for (let k = 0; k < 3; k++) {
      const ph = (TAU * k) / 3;
      ctx.strokeStyle = `rgba(255,251,244,${0.34 + 0.30 * strike})`;
      ctx.lineWidth = 1.1;
      ctx.beginPath();
      for (let i = 0; i <= n; i++) {
        const o = (i % n) * 4;
        const s = (i % n) / n;
        let off = amp * breathe * Math.sin(TAU * N * s + ph + drift);
        if (over > 0.01) off += over * amp * 0.5 * Math.sin(TAU * 2 * N * s - 2 * drift + ph);
        const x = pts[o] + pts[o + 2] * off, y = pts[o + 1] + pts[o + 3] * off;
        i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y);
      }
      ctx.stroke();
    }

    // the crossings catch the light: a faint brightening where the strands
    // meet, on the beat only
    if (strike > 0.25) {
      ctx.fillStyle = `rgba(255,255,252,${0.5 * strike * (0.4 + 0.6 * c.high)})`;
      for (let i = 0; i < n; i += 3) {
        const s = i / n;
        // strands cross where sin(θ) = sin(θ ± 2π/3): θ = π/2 + kπ/2 ···
        const th = TAU * N * s + drift;
        const q = Math.abs(((th % Math.PI) + Math.PI) % Math.PI - Math.PI / 2);
        if (q < 0.06) {
          const o = i * 4;
          ctx.fillRect(pts[o] - 1.1, pts[o + 1] - 1.1, 2.2, 2.2);
        }
      }
    }
  },
};
