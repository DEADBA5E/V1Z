// dead-automata-sierpinski — Rule 90, the Sierpinski gasket, grown row by row.
//
// Rule 90 is one of the simplest cellular automata there is (each cell becomes
// the XOR of its two neighbours) and from a single seed it writes the Sierpinski
// gasket exactly: Pascal's triangle taken mod 2. The gasket grows downward out
// of one cell, row by row, its nested triangles reading as one bright fractal
// over the scene — transparent everywhere a cell is off. It re-seeds on each
// phrase, so the fractal is born again with the music; the bass sets how bright
// it burns, the beat flares the newest row, and a drop collapses it back to a
// point and lets it regrow.

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function momentIndex(r, t) {
  let n = 0;
  for (const m of r.moments) { if (m.t > t) break; n++; }
  return n;
}

export default {
  name: "dead-automata-sierpinski",
  about: "Rule 90 writes the Sierpinski gasket, Pascal's triangle mod 2, grown row by row out of one cell; re-seeded each phrase",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const epoch = momentIndex(r, t);
    const since = Math.max(0, t - (epoch > 0 ? r.moments[epoch - 1].t : 0));

    const cell = Math.max(5, Math.min(12, Math.round(Math.min(w, h) / 80)));
    const top = h * 0.03;
    const maxDepth = Math.floor((h - top - h * 0.03) / cell);
    const depth = Math.min(maxDepth, Math.floor(since * 5));

    const cx = w / 2;
    const strike = Math.pow(1 - c.phase, 2);
    const baseA = 0.4 + 0.5 * c.low;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // a drop collapses the gasket: a brief soft flash where the seed will be
    let flash = 0;
    if (epoch > 0) {
      const m = r.moments[epoch - 1];
      if (m.kind === "drop" && t - m.t < 0.5) flash = 1 - (t - m.t) / 0.5;
    }
    if (flash > 0) {
      const g = ctx.createRadialGradient(cx, top, 0, cx, top, cell * 6);
      g.addColorStop(0, `rgba(255,255,250,${0.6 * flash})`);
      g.addColorStop(1, "rgba(255,250,240,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(cx, top, cell * 6, 0, Math.PI * 2); ctx.fill();
    }

    const half = cell * 0.5;
    // halo pass
    ctx.fillStyle = `rgba(255,250,240,${0.16 + 0.2 * strike})`;
    ctx.beginPath();
    for (let rr = 0; rr <= depth; rr++) {
      const y = top + rr * cell;
      for (let cc = 0; cc <= rr; cc++) {
        if ((cc & rr) !== cc) continue;
        const x = cx + (cc - rr / 2) * cell;
        ctx.rect(x - half, y - half, cell, cell);
      }
    }
    ctx.fill();
    // core pass: the crisp square of each live cell
    ctx.fillStyle = `rgba(255,255,252,${baseA * (0.7 + 0.3 * c.full)})`;
    ctx.beginPath();
    for (let rr = 0; rr <= depth; rr++) {
      const y = top + rr * cell;
      for (let cc = 0; cc <= rr; cc++) {
        if ((cc & rr) !== cc) continue;
        const x = cx + (cc - rr / 2) * cell;
        ctx.rect(x - half * 0.6, y - half * 0.6, cell * 0.6, cell * 0.6);
      }
    }
    ctx.fill();
    // the freshest rows flare on the beat
    if (strike > 0.02) {
      const lo = Math.max(0, depth - 5);
      ctx.fillStyle = `rgba(255,255,250,${0.5 * strike})`;
      ctx.beginPath();
      for (let rr = lo; rr <= depth; rr++) {
        const y = top + rr * cell;
        for (let cc = 0; cc <= rr; cc++) {
          if ((cc & rr) !== cc) continue;
          const x = cx + (cc - rr / 2) * cell;
          ctx.rect(x - half, y - half, cell, cell);
        }
      }
      ctx.fill();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
