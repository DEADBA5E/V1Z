// dead-type-wipe — the word cut in by a wipe: a bright edge sweeps down the
// frame and prints the type as it goes, then lifts it back off.
//
// A wipe is the film transition where a moving edge reveals the next shot;
// here the next shot is the word, and the edge is a blade of light that runs
// the frame like a squeegee over a print. Above the edge the word is inked
// bright, below it only a faint ghost of the letters waits; the edge itself
// carries a rim of light. It sweeps in over a phrase and back out over the
// next, the kick steps it forward a notch, and a drop snaps it fully across
// so the word flashes in whole. Light on nothing: only the type and the
// blade are drawn, the scene shows through the unprinted part.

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
  name: "dead-type-wipe",
  about: "the word cut in by a wipe: a blade of light sweeps down and prints the type, then lifts it off; a drop snaps it fully across",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const text = word();
    ctx.clearRect(0, 0, w, h);
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);

    // the word, sized to the frame
    const wide = w * 0.86, high = h * 0.30;
    ctx.font = `100px ${FACE}`;
    const natural = ctx.measureText(text).width;
    const px = Math.min((wide / natural) * 100, high);
    ctx.font = `${px}px ${FACE}`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    const cy = h * 0.50;

    // the wipe sweeps in over one phrase and back out over the next
    const phrase = 8 * 4 * beat;
    const base = 1 - Math.abs(1 - 2 * ((t % (2 * phrase)) / (2 * phrase)));
    // a drop snaps the blade fully across, then lets it ride
    let pos = base;
    if (d && d.age < 2 * beat) pos = Math.max(pos, Math.min(1, d.age / (2 * beat)));
    // the kick steps the blade forward a notch
    pos = Math.min(1, pos + 0.06 * Math.pow(1 - c.phase, 3));
    const yEdge = pos * h;

    // the unprinted ghost, faint but holding the word's shape
    ctx.fillStyle = "rgba(255,250,244,0.16)";
    ctx.fillText(text, w / 2, cy);

    // the printed part above the blade
    ctx.save();
    ctx.beginPath();
    ctx.rect(0, 0, w, yEdge);
    ctx.clip();
    ctx.fillStyle = `rgba(255,252,246,${(0.72 + 0.28 * Math.pow(1 - c.phase, 2)).toFixed(3)})`;
    ctx.fillText(text, w / 2, cy);
    ctx.restore();

    // the blade: a rim of light at the edge, brighter on the kick
    const glow = 0.30 + 0.70 * Math.pow(1 - c.phase, 2);
    const lw = Math.max(1, h * 0.0016);
    ctx.lineCap = "round";
    for (let k = 0; k < 3; k++) {
      ctx.strokeStyle = `rgba(255,251,244,${(0.9 * glow * (0.35 - 0.1 * k)).toFixed(3)})`;
      ctx.lineWidth = lw * (1 + k * 2.4);
      ctx.beginPath();
      ctx.moveTo(w * 0.05, yEdge);
      ctx.lineTo(w * 0.95, yEdge);
      ctx.stroke();
    }
  },
};
