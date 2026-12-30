// dead-spiro-chords — a cardioid woven from straight chords.
//
// Take n points equally spaced on a circle and join each to the point k times
// round; the straight chords pack themselves against a curve they never touch,
// their envelope. For k = 2 the envelope is the cardioid, for k = 3 the
// nephroid, for k = 4 a three-cusped epicycloid — one family of straight
// lines, each a different heart, the curve built from nothing but its tangents.
// Here the lows set how many chords, the mids turn the whole heart, the beat
// brightens the chords, and each drop steps k to the next envelope, the heart
// re-woven line by line. Light on nothing: only the chords sit over the scene.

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
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastOf(r, t, kind) {
  let n = -1, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (!kind || m.kind === kind) { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

const ENVELOPES = [2, 3, 4, 5, 6, 7]; // k: cardioid, nephroid, and on

export default {
  name: "dead-spiro-chords",
  about: "a cardioid woven from straight chords: join each of n points on a circle to the point k times round and the chords pack into an envelope — k=2 the cardioid, k=3 the nephroid; the beat brightens, a drop re-weaves",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const drop = lastOf(r, t, "drop");
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) / 2;
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const k = ENVELOPES[(drop ? drop.n + 1 : 0) % ENVELOPES.length];
    const n = 64 + Math.round(96 * c.low);        // how many chords
    const R = S * 0.85;                           // the base circle
    const turn = t * (0.06 + 0.25 * c.mid);
    const pulse = Math.pow(1 - c.phase, 2);

    // chord from point i to point k·i, all in one path
    ctx.lineCap = "round";
    ctx.strokeStyle = `rgba(255,253,248,${0.32 + 0.38 * c.high})`;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let i = 0; i < n; i++) {
      const a0 = turn + (i / n) * TAU;
      const a1 = turn + ((i * k) % n) * (TAU / n);
      ctx.moveTo(cx + R * Math.cos(a0), cy + R * Math.sin(a0));
      ctx.lineTo(cx + R * Math.cos(a1), cy + R * Math.sin(a1));
    }
    ctx.stroke();

    // the beat brightens the chords and lifts the envelope's edge
    if (pulse > 0.01) {
      ctx.globalCompositeOperation = "lighter";
      ctx.strokeStyle = `rgba(255,255,250,${0.45 * pulse})`;
      ctx.lineWidth = 1.1;
      ctx.beginPath();
      for (let i = 0; i < n; i++) {
        const a0 = turn + (i / n) * TAU;
        const a1 = turn + ((i * k) % n) * (TAU / n);
        ctx.moveTo(cx + R * Math.cos(a0), cy + R * Math.sin(a0));
        ctx.lineTo(cx + R * Math.cos(a1), cy + R * Math.sin(a1));
      }
      ctx.stroke();
      ctx.globalCompositeOperation = "source-over";
    }

    // a drop re-weaves: the base circle flashes where the chords are struck
    if (drop && drop.age < beat) {
      const p = drop.age / beat;
      ctx.globalCompositeOperation = "lighter";
      ctx.strokeStyle = `rgba(255,255,252,${0.5 * Math.pow(1 - p, 2)})`;
      ctx.lineWidth = 1.4;
      ctx.beginPath();
      ctx.arc(cx, cy, R, 0, TAU);
      ctx.stroke();
      ctx.globalCompositeOperation = "source-over";
    }
  },
};
