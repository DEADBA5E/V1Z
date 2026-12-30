// dead-spiro-guilloche — the rose-engine rosette at the heart of a banknote.
//
// Guilloché is turned by a rose engine: a lathe whose chuck rocks while it
// turns, so the cutting point draws a circle modulated by a sum of sinusoids:
//     r(θ) = R + A₁·sin(n₁·θ) + A₂·sin(n₂·θ)
// with n₁ and n₂ whole and coprime the line closes after one turn into a
// flower whose crossings, not the line, carry the pattern. The rosette is the
// same line re-cut many times with the rocking phase nudged, so a sheaf of
// hairlines fans out into the engraved bloom banknotes wear. Here the phase
// sheaf opens with the mids, the bass swells the first harmonic, the highs
// add the second, and each drop re-cuts the rosette on a fresh pair of teeth.
// Light on nothing: only the sheaf of hairlines sits over the scene.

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

// coprime tooth pairs; the crossings count is their product
const TEETH = [[5, 7], [4, 7], [3, 8], [5, 8], [6, 7], [4, 9]];
const N = 900;

export default {
  name: "dead-spiro-guilloche",
  about: "the rose-engine rosette of a banknote: a circle cut by two sine teeth, re-cut in a sheaf of phases; the bass swells it, the mids open the sheaf, the highs add the ripple, a drop re-teeths it",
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

    const [n1, n2] = TEETH[(drop ? drop.n + 1 : 0) % TEETH.length];
    const A1 = 0.16 + 0.16 * c.low;              // the first tooth swells with bass
    const A2 = 0.05 + 0.10 * c.high;             // the highs add the fine ripple
    const R = 1;                                  // base radius, unit scale
    const scale = (S * 0.92) / (R + A1 + A2);     // fit the outer reach
    const turn = t * (0.06 + 0.12 * c.mid);       // the rosette turns slowly
    const sheaf = 3 + Math.round(6 * c.mid);      // how many re-cuts the engine lays

    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // one re-cut per phase, fanned around the master
    for (let s = 0; s < sheaf; s++) {
      const ph = turn + (s / sheaf) * (0.6 + 0.5 * c.mid);
      const alpha = 0.10 + 0.34 * (1 - s / sheaf);
      ctx.strokeStyle = `rgba(255,253,248,${alpha})`;
      ctx.lineWidth = s === 0 ? 1.2 : 0.8;
      ctx.beginPath();
      for (let i = 0; i <= N; i++) {
        const th = (i / N) * TAU;
        const rad = R + A1 * Math.sin(n1 * th + ph) + A2 * Math.sin(n2 * th + ph * 1.3);
        const x = cx + rad * Math.cos(th) * scale;
        const y = cy + rad * Math.sin(th) * scale;
        if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.closePath();
      ctx.stroke();
    }

    // the beat brightens the crossings with a soft pulse along the master
    const pulse = Math.pow(1 - c.phase, 2);
    ctx.globalCompositeOperation = "lighter";
    ctx.strokeStyle = `rgba(255,255,250,${0.35 * pulse})`;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let i = 0; i <= N; i++) {
      const th = (i / N) * TAU;
      const rad = R + A1 * Math.sin(n1 * th + turn) + A2 * Math.sin(n2 * th + turn * 1.3);
      const x = cx + rad * Math.cos(th) * scale;
      const y = cy + rad * Math.sin(th) * scale;
      if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.closePath();
    ctx.stroke();

    // a drop re-cuts: a ring sweeps out as the new rosette is laid
    if (drop && drop.age < 1.5 * beat) {
      const p = drop.age / (1.5 * beat);
      ctx.strokeStyle = `rgba(255,255,252,${0.5 * Math.pow(1 - p, 2)})`;
      ctx.lineWidth = 1.3;
      ctx.beginPath();
      ctx.arc(cx, cy, S * 0.9 * Math.pow(p, 0.5), 0, TAU);
      ctx.stroke();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
