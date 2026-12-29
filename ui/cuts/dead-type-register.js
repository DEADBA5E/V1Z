// dead-type-register — the word as a press run out of register, slammed true.
//
// A letterpress pulls one sheet per plate; when the plates slip, the passes
// separate into ghost images that drift apart — misregistration. Here the
// word is pulled in five passes at once, each pass offset from true by its
// own slip, and the kick walks every pass one notch toward register; a drop
// slams all five into perfect register in one bright hit, then the slips
// creep back in over the bars that follow. The lows hold the passes down,
// the highs let them flutter. Light on nothing: only the passes are inked.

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

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

export default {
  name: "dead-type-register",
  about: "the word pulled in five press passes that drift out of register; the kick walks them a notch truer, a drop slams them into one bright hit",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const text = word();
    ctx.clearRect(0, 0, w, h);
    const beat = 60 / r.bpm;
    const bar = 4 * beat;
    const d = lastDrop(r, t);

    // the slip: after a drop the passes sit in register and creep back apart
    // over eight bars; without a drop they breathe gently around true
    const creep = d ? Math.min(1, d.age / (8 * bar)) : 0;
    const flutter = 0.25 + 0.75 * c.high;
    const PASSES = 5;
    // how far apart the passes sit right now, in pixels of slip
    const maxSlip = h * 0.05;
    const spread = d
      ? maxSlip * Math.pow(creep, 1.6)
      : maxSlip * (0.35 + 0.65 * (0.5 + 0.5 * Math.sin(t * 0.23))) * flutter;

    // one line of type centred on the frame
    const wide = w * 0.84, high = h * 0.34;
    ctx.font = `100px ${FACE}`;
    const natural = ctx.measureText(text).width;
    const px = Math.min((wide / natural) * 100, high);
    ctx.font = `${px}px ${FACE}`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    const cx = w / 2, cy = h / 2;

    // the kick's snap: the offsets shiver on the beat
    const snap = Math.pow(1 - c.phase, 2) * h * 0.004;

    for (let k = 0; k < PASSES; k++) {
      // each pass has its own fixed slip direction; its size follows spread
      const ang = TAU(k);
      const slip = spread * (0.35 + 0.65 * hash(k * 17 + 5));
      const dx = Math.cos(ang) * slip + Math.cos(ang * 3) * snap;
      const dy = Math.sin(ang) * slip * 0.6 + Math.sin(ang * 2) * snap;
      // in register the five passes land as one; out of it they are ghosts
      const a = 0.16 + 0.84 * (1 - spread / (maxSlip + 1e-6)) * (k === 0 ? 1 : 0.6);
      ctx.fillStyle = `rgba(255,251,244,${a.toFixed(3)})`;
      ctx.fillText(text, cx + dx, cy + dy);
    }

    function TAU(k) { return hash(k * 31 + 2) * Math.PI * 2; }
  },
};
