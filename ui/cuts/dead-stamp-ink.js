// dead-stamp-ink — the rubber stamp that lands on the drop.
//
// The word is cut in rubber: it hangs over the scene and comes down slowly
// through the build, landing on the drop with a thud — an inked edge, a soft
// halo and a burst of spatter flying off the mark. Between drops it lifts and
// descends again, so the whole track is one slow stamp. The ink pools at the
// glyphs' edges (the bright rim), and the stencil's own gaps let the scene
// show through. Light on nothing: everywhere but the mark stays transparent.

const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();
const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';
const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz;
  const u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const at = (arr) => arr[i] + (arr[j] - arr[i]) * f;
  return { beat: b, phase, bar, low: at(e.low), mid: at(e.mid), high: at(e.high), full: at(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// fixed spatter directions, flung off the mark on each drop
const SPAT = Array.from({ length: 44 }, (_, i) => {
  let s = (0x9e3779b9 ^ ((i + 1) * 2654435761)) >>> 0;
  const rnd = () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
  return { a: rnd() * TAU, v: 0.35 + rnd() * 0.85, r: 1.5 + rnd() * 4.5, j: rnd() };
});

// set the word to fill `wide` x `high` with tracking `gap` (ems), centred on (cx, cy)
function set(ctx, text, cx, cy, wide, high, gap, paint) {
  ctx.font = `100px ${FACE}`;
  const letters = [...text];
  const widths = letters.map((l) => ctx.measureText(l).width);
  const natural = widths.reduce((a, b) => a + b, 0) + gap * 100 * (letters.length - 1);
  const px = Math.min((wide / natural) * 100, high);
  ctx.font = `${px}px ${FACE}`;
  ctx.textBaseline = "middle";
  ctx.textAlign = "left";
  const k = px / 100;
  let x = cx - (natural * k) / 2;
  for (let i = 0; i < letters.length; i++) { paint(letters[i], x, cy); x += (widths[i] + gap * 100) * k; }
}

export default {
  name: "dead-stamp-ink",
  about: "the word as a rubber stamp: it hangs over the scene and comes down slowly through the build, landing on the drop with an inked edge and a burst of spatter; between drops it lifts again",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const dropLen = beat * (r.beats_per_bar || 4) * 16; // the drops are 16 bars apart
    const p = d ? Math.min(1, d.age / dropLen) : 1;     // 0 at a drop, 1 at the next
    const text = word();

    ctx.clearRect(0, 0, w, h);

    // the slow lift: highest halfway between drops, landed at each drop
    const cyc = Math.sin(Math.PI * p);
    const lift = cyc * cyc;                              // 0 landed, 1 lifted
    const scale = 0.9 + 0.1 * (1 - lift);
    const alpha = 0.62 + 0.38 * (1 - lift);
    // a drop just landed: the thud, then it settles
    const thud = d && d.age < 0.55 ? Math.pow(1 - d.age / 0.55, 2) : 0;
    const settle = d && d.age < 0.5 ? 1 + 0.13 * Math.exp(-d.age / 0.11) : 1;
    const strike = Math.pow(1 - c.phase, 3);

    const cy = h / 2 + h * 0.22 * lift;
    const cx = w / 2 + Math.sin(t * 0.5) * w * 0.006;
    const wide = w * 0.8 * scale * settle;
    const high = h * 0.38 * scale * settle;
    const gap = 0.07;

    // soft halo where it lands
    if (thud > 0) {
      ctx.globalCompositeOperation = "lighter";
      const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, w * 0.4);
      g.addColorStop(0, `rgba(255,250,244,${0.28 * thud})`);
      g.addColorStop(1, "rgba(255,250,244,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(cx, cy, w * 0.4, 0, TAU); ctx.fill();
      ctx.globalCompositeOperation = "source-over";
    }

    // ink spatter flung off the mark
    if (thud > 0) {
      ctx.globalCompositeOperation = "lighter";
      ctx.fillStyle = `rgba(255,252,246,${0.8 * thud})`;
      ctx.beginPath();
      const R = w * 0.2;
      const fly = 1 - Math.pow(1 - thud, 0.5);
      for (const s of SPAT) {
        const rr = R + s.v * w * 0.42 * fly;
        const x = cx + Math.cos(s.a) * rr;
        const yy = cy + Math.sin(s.a) * rr;
        const rad = s.r * (1 - thud * 0.65);
        if (rad <= 0.2) continue;
        ctx.moveTo(x + rad, yy); ctx.arc(x, yy, rad, 0, TAU);
      }
      ctx.fill();
      ctx.globalCompositeOperation = "source-over";
    }

    // the mark itself: the ink pools at the edges, so the rim is the brightest part
    ctx.lineJoin = "round";
    ctx.lineWidth = Math.max(1.1, h * 0.0055);
    ctx.strokeStyle = `rgba(255,255,250,${alpha})`;
    set(ctx, text, cx, cy, wide, high, gap, (l, x, y) => ctx.strokeText(l, x, y));

    ctx.fillStyle = `rgba(255,250,242,${Math.min(1, 0.74 * alpha + 0.1 * strike)})`;
    set(ctx, text, cx, cy, wide, high, gap, (l, x, y) => ctx.fillText(l, x, y));
  },
};
