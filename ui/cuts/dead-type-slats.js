// dead-type-slats — the word behind a venetian blind the kick turns.
//
// The word is stencilled on the wall and hung behind a blind: a row of thin
// slats that turn on their axes. Seen edge-on a slat shows nothing of the
// word; face-on it shows its whole strip. The kick gives the blind a turn
// toward open, the mids hold it ajar, and a drop sweeps it fully open and
// shut once like a shutter on a flash. Between turns the slats hang still
// and the word reads through the gaps as striped light. Light on nothing:
// only the word's strips are drawn; where a slat is closed the scene shows.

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

// the stencilled word, painted once per word/size change
let plate = null, plateFor = "", plateW = 0, plateH = 0;

function wordPlate(text, W, H) {
  if (plate && plateFor === text && plateW === W && plateH === H) return plate;
  plate = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(W, H) : Object.assign(document.createElement("canvas"), { width: W, height: H });
  const c = plate.getContext("2d");
  c.clearRect(0, 0, W, H);
  const px = Math.min(H * 0.9, (W * 0.94) / Math.max(1, text.length * 0.62));
  c.font = `${px}px ${FACE}`;
  c.textAlign = "center";
  c.textBaseline = "middle";
  c.fillStyle = "rgba(255,251,244,1)";
  c.fillText(text, W / 2, H / 2);
  plateFor = text; plateW = W; plateH = H;
  return plate;
}

export default {
  name: "dead-type-slats",
  about: "the word stencilled behind a venetian blind: the kick turns the slats, the mids hold them ajar, a drop sweeps the blind open and shut",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const text = word();
    ctx.clearRect(0, 0, w, h);
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);

    // the blind's angle: it hangs ajar at the mids' level, the kick pushes it
    // open, and a drop swings it through one full open-and-shut. It never
    // closes past reading: from across the room the word has to hold.
    const kickPush = Math.pow(1 - c.phase, 2);
    let open = 0.55 + 0.3 * c.mid + 0.25 * kickPush;          // 0 = edge-on, 1 = face-on
    if (d && d.age < 2 * beat) {
      const u = d.age / (2 * beat);
      open = 0.35 + 0.65 * Math.sin(u * Math.PI);             // a sweep, never a blackout
    }
    open = Math.max(0.3, Math.min(1, open));

    // the blind: slats fine against the letter height — about eight strips to
    // a letter whatever the word's size — the word painted on the wall
    // behind; each slat shows the strip of the word its face catches
    const plate = wordPlate(text, w, h);
    const px = Math.min(h * 0.34, (w * 0.94) / Math.max(1, text.length * 0.62));
    const pitch = Math.max(3, px / 8);
    const top = h / 2 - px * 0.62;
    const slats = Math.ceil((px * 1.24) / pitch);
    // a slat turned to angle θ catches cos θ of its strip; edge-on it is a line
    const show = Math.abs(open);                               // face-on fraction
    const stripH = Math.max(0.5, pitch * show);
    const y0 = (pitch - stripH) / 2;
    if (stripH > 0.6) {
      for (let k = 0; k < slats; k++) {
        const y = top + k * pitch + y0;
        ctx.drawImage(plate, 0, y, w, stripH, 0, y, w, stripH);
      }
    }
    // the slats' own edges catch a hair of light where they cross the word
    ctx.fillStyle = `rgba(255,250,242,${(0.06 + 0.08 * (1 - show)).toFixed(3)})`;
    for (let k = 0; k <= slats; k++) {
      ctx.fillRect(w * 0.07, top + k * pitch - 0.5, w * 0.86, 1);
    }
  },
};
