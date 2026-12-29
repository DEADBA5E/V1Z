// dead-frame-letterbox — the projector's aperture, breathing.
//
// Cinema is the frame you choose: here the matte rails of the projector gate
// (drawn as the light that rims them — a stack of hairlines spilling off the
// aperture's edge) morph between the classical ratios: 1.85, 2.00, 2.20,
// 2.39, one per four-bar phrase, eased over a bar the way an optical printer
// would move the matte. The low band breathes the aperture a little.
//
// On the drop the matte opens to full frame — the "open-matte" moment —
// holds a beat, and closes back over a bar. The centre notches (the matte
// box's alignment marks) brighten on every beat.

const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, bar: find(bars), low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastOf(r, t, kind) {
  let n = -1, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (!kind || m.kind === kind) { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

const ASPECTS = [1.85, 2.0, 2.2, 2.39];
const smooth = (x) => (x <= 0 ? 0 : x >= 1 ? 1 : x * x * (3 - 2 * x));

export default {
  name: "dead-frame-letterbox",
  about: "the projector's aperture breathing: matte rails of light morphing 1.85 to 2.39 with the phrases, opening to full frame on the drop",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beatLen = 60 / r.bpm;
    const phrase = lastOf(r, t, "phrase");
    const d = lastOf(r, t, "drop");

    ctx.clearRect(0, 0, w, h);

    // which ratio, and the eased morph from the last one over a bar
    const pn = phrase ? phrase.n : 0;
    const cur = ASPECTS[pn % ASPECTS.length];
    const prev = ASPECTS[(pn + ASPECTS.length - 1) % ASPECTS.length];
    const morph = phrase ? smooth(Math.min(1, phrase.age / (4 * beatLen))) : 1;
    const A = prev + (cur - prev) * morph;

    // the matte height for the ratio, breathed by the lows
    let H = Math.max(6, (h - w / A) / 2);
    H *= 1 + 0.16 * (c.low - 0.5);
    H = Math.max(5, Math.min(h * 0.30, H));

    // the drop: open to full frame fast, hold a beat, close over a bar
    let openK = 0;   // 0 = matted, 1 = open
    if (d) {
      const a = d.age;
      if (a < 0.5 * beatLen) openK = smooth(a / (0.5 * beatLen));
      else if (a < 1.5 * beatLen) openK = 1;
      else if (a < 1.5 * beatLen + 4 * beatLen) openK = 1 - smooth((a - 1.5 * beatLen) / (4 * beatLen));
    }
    H *= (1 - openK) * 0.98 + 0.02;
    H = Math.max(3, H);

    const strike = Math.pow(1 - c.phase, 2);
    const base = 0.30 + 0.45 * strike + 0.25 * c.full;

    // the rails: a stack of hairlines spilling out from the aperture's edge,
    // the innermost the hottest — the light a matte catches
    const NL = 6, STEP = Math.min(w, h) * 0.009;
    for (const sgn of [1, -1]) {
      const edge = sgn > 0 ? H : h - H;
      for (let i = 0; i < NL; i++) {
        const y = edge - sgn * i * STEP;
        const al = base * Math.pow(1 - i / NL, 1.6);
        ctx.strokeStyle = `rgba(255,251,244,${al})`;
        ctx.lineWidth = i === 0 ? 1.8 : 1;
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(w, y);
        ctx.stroke();
      }
    }

    // the matte-box alignment notches: centre marks and third marks on the
    // aperture edge, brightening on the beat
    ctx.strokeStyle = `rgba(255,255,250,${0.35 + 0.5 * strike})`;
    ctx.lineWidth = 1.4;
    const nl = Math.min(w, h) * 0.014;
    ctx.beginPath();
    for (const fx of [0.5, 1 / 3, 2 / 3]) {
      const x = w * fx, half = fx === 0.5 ? nl : nl * 0.6;
      ctx.moveTo(x - half, H); ctx.lineTo(x + half, H);
      ctx.moveTo(x - half, h - H); ctx.lineTo(x + half, h - H);
    }
    // corner rests of the matte: short verticals at the rail ends
    for (const y of [H, h - H]) {
      ctx.moveTo(0, y - nl * 0.7); ctx.lineTo(0, y + nl * 0.7);
      ctx.moveTo(w, y - nl * 0.7); ctx.lineTo(w, y + nl * 0.7);
    }
    ctx.stroke();

    // while the matte is morphing, its target edge shows as a ghost line
    if (morph < 0.99 && openK < 0.05) {
      const Ht = Math.max(6, (h - w / cur) / 2) * (1 + 0.16 * (c.low - 0.5));
      ctx.strokeStyle = `rgba(255,246,236,${0.22 * (1 - morph)})`;
      ctx.lineWidth = 0.8;
      ctx.setLineDash([5, 7]);
      ctx.beginPath();
      ctx.moveTo(0, Ht); ctx.lineTo(w, Ht);
      ctx.moveTo(0, h - Ht); ctx.lineTo(w, h - Ht);
      ctx.stroke();
      ctx.setLineDash([]);
    }
  },
};
