// dead-nodal-seiche — a basin sloshing in a seiche, its surface a standing
// wave.
//
// In a closed basin the water can stand in modes η(x,t) = A·cos(nπx/L)·
// cos(ω_n t): the surface rises and falls in place, antinodes at the walls and
// n−1 nodes across the width where the surface never moves, with frequencies
// ω_n = √(g k_n tanh(k_n h)), k_n = nπ/L. Drawn here as the surface itself —
// one bright line across a faint tank — sloshing with the track. The bass
// picks the mode n, the mids the height of the swell, and the highs sharpen
// the crests. A drop throws it into a high, short mode. Light on nothing.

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
  name: "dead-nodal-seiche",
  about: "a basin sloshing in a seiche: one bright surface line standing in n modes across a faint tank, its nodes never moving; the bass picks n, a drop throws a short high mode",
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
    const waterY = h * 0.42;
    const bottom = h * 0.72;

    // the mode n from the bass; a drop throws a high, short mode
    let n = Math.max(1, Math.min(7, 1 + Math.round(c.low * 6)));
    let flash = 0;
    if (d && d.age < beat * 2) {
      n = 7;
      flash = Math.pow(1 - d.age / (beat * 2), 2);
    }

    // ω_n ∝ √k_n ∝ √n (shallow-water: ω = √(g k tanh(k h)))
    const omega = TAU * (r.bpm / 60) * 0.4 * Math.sqrt(n);
    const amp = (bottom - waterY) * (0.45 + 0.5 * c.mid) * (1 + 1.4 * flash);
    const env = Math.min(1, 0.5 + 0.5 * c.full + 0.4 * flash);
    const osc = Math.cos(omega * t);

    // the surface: cos(nπx/L) antinodes at the walls
    const S = 160;
    const surf = new Array(S + 1);
    for (let i = 0; i <= S; i++) {
      const x = x0 + (i / S) * L;
      surf[i] = [x, waterY - amp * Math.cos(n * Math.PI * (i / S)) * osc];
    }

    const draw = (lw, a) => {
      ctx.beginPath();
      ctx.moveTo(surf[0][0], surf[0][1]);
      for (let i = 1; i <= S; i++) ctx.lineTo(surf[i][0], surf[i][1]);
      ctx.strokeStyle = `rgba(255,250,242,${a})`;
      ctx.lineWidth = lw;
      ctx.lineCap = "round";
      ctx.stroke();
    };
    draw(4.4, 0.14 * env);
    draw(1.6, 0.75 * env);

    // the faint tank: floor and walls
    ctx.strokeStyle = `rgba(255,246,232,${0.18 + 0.1 * c.full})`;
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.moveTo(x0, bottom); ctx.lineTo(x1, bottom);
    ctx.moveTo(x0, bottom); ctx.lineTo(x0, waterY - 0.5 * (bottom - waterY));
    ctx.moveTo(x1, bottom); ctx.lineTo(x1, waterY - 0.5 * (bottom - waterY));
    ctx.stroke();

    // the nodes: the points on the surface that never move
    ctx.fillStyle = `rgba(255,255,250,${0.4 + 0.3 * strike})`;
    ctx.beginPath();
    for (let k = 0; k < n - 1; k++) {
      const x = x0 + L * (k + 0.5) / n;
      ctx.moveTo(x + 1.8, waterY); ctx.arc(x, waterY, 1.8, 0, TAU);
    }
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
