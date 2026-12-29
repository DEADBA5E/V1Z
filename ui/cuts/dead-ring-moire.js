// dead-ring-moire — two spirals cut against each other: one turns one way,
// one the other, and where they cross a family of rings streams outward.
//
// Two Archimedean spirals of opposite handedness are drawn through each
// other; their interference is a family of rings, and turning the pair makes
// the rings stream — outward as the spirals open, inward as they close. The
// beat steps the turning on; a drop reverses the stream and the rings fall
// back into the centre. The lows open the pitch, the highs set the shimmer.
// Light on nothing: only the two hairlines and what they make together.

const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats);
  const e = r.energy, hz = e.hz;
  const at = (tt) => {
    const u = Math.max(0, Math.min(e.full.length - 1, tt * hz));
    const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
    return (arr) => arr[i] + (arr[j] - arr[i]) * f;
  };
  const nxt = b + 1 < beats.length ? beats[b + 1] : beats[b] + len;
  return { beat: b, phase: b < 0 ? 0 : Math.min(1, (t - beats[b]) / (nxt - beats[b])), bar: find(bars), low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function dropInfo(r, t) {
  let last = null, count = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { last = m; count++; } }
  return last && { t: last.t, age: t - last.t, count };
}

export default {
  name: "dead-ring-moire",
  about: "two Archimedean spirals of opposite handedness turned against each other: their interference is a family of rings streaming out, or in on a drop",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h);
    const beatLen = 60 / r.bpm;
    const barLen = beatLen * (r.beats_per_bar || 4);
    const d = dropInfo(r, t);

    // the turning: a slow drift, stepped on at every beat, reversed after a drop
    const reversal = d && d.age < barLen ? -(1 + 1.5 * Math.exp(-d.age / barLen)) : 1;
    const drift = 0.05 * reversal;
    const step = 0.085;
    const phi = drift * t + step * (c.beat + Math.min(1, c.phase * 1.7));

    // the spirals' pitch opens with the lows
    const pitch = S * 0.0135 * (1 + 0.3 * (c.low - 0.5));
    const r0 = S * 0.02, r1 = S * 0.75;
    const turns = (r1 - r0) / pitch;
    const shimmer = 0.9 + 0.25 * c.high;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    for (const handed of [1, -1]) {
      ctx.strokeStyle = `rgba(255,253,246,${0.115 * shimmer})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      const SEG = Math.round(turns * 40);
      const rot = handed * phi;
      for (let k = 0; k <= SEG; k++) {
        const th = (k / SEG) * turns * TAU;
        const rr = r0 + (pitch * th) / TAU;
        const a = rot + handed * th;
        const x = cx + rr * Math.cos(a), y = cy + rr * Math.sin(a);
        if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }

    // the hub: a small still point where the two are born
    ctx.fillStyle = "rgba(255,255,250,0.4)";
    ctx.beginPath();
    ctx.arc(cx, cy, 1.8 + 1.6 * Math.pow(1 - c.phase, 2), 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
