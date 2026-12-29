// dead-type-ticker — the word as press: an endless tape that the kick steps.
//
// Three ribbons of the word run the frame like a news tape crossed with a
// letterpress proof press: the kick advances each ribbon one hard step, and
// between kicks it coasts at a speed the full band sets, so the type lurches
// with the music the way a stepper-fed press does. The drop throws the top
// and bottom ribbons into reverse for a bar. The middle ribbon runs large
// and slow, the outer two small and quick, so the wall reads as one press
// with three drums. Light on nothing: only the type is inked, the scene
// shows between the ribbons.

const TAU = Math.PI * 2;
const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';
const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();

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

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-type-ticker",
  about: "the word as a press: three ribbons of type that the kick steps forward a notch and the band coasts; a drop reverses the outer drums for a bar",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const text = word() + " \u00B7 ";      // the tape's segment
    ctx.clearRect(0, 0, w, h);
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);
    // a drop: the outer drums reverse for a bar, easing back through the kick
    const flip = d && d.age < 4 * beat ? -1 : 1;

    // three drums: size, height, direction, speed against the middle one
    const drums = [
      { px: h * 0.34, y: h * 0.50, dir: 1, rate: 1.0, alpha: 0.92 },
      { px: h * 0.13, y: h * 0.18, dir: -1, rate: 1.9, alpha: 0.5 },
      { px: h * 0.13, y: h * 0.82, dir: -1, rate: 1.9, alpha: 0.5 },
    ];

    for (const dr of drums) {
      ctx.font = `${dr.px}px ${FACE}`;
      ctx.textBaseline = "middle";
      ctx.textAlign = "left";
      const seg = ctx.measureText(text).width;
      // the feed: a hard step each beat (quantised to the segment's advance)
      // plus a coast between beats that the band drives
      const stepPx = seg / text.length;                 // one character a beat
      const steps = c.beat + Math.pow(c.phase, 3) * (0.55 + 0.45 * c.low);
      const coast = t * 8 * (0.25 + 0.75 * c.full);
      const feed = (steps * stepPx + coast * dr.rate) * dr.dir * flip;
      const off = ((feed % seg) + seg) % seg;
      // ink the tape: each segment once across the frame and one spare
      const dir = dr.dir * flip;
      ctx.fillStyle = `rgba(255,251,244,${dr.alpha})`;
      for (let x = -seg; x < w + seg; x += seg) {
        const sx = dir > 0 ? x - off + seg : x + off - seg;
        ctx.fillText(text, sx, dr.y);
      }
    }
  },
};
