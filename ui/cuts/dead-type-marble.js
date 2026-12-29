// dead-type-marble — suminagashi: ink rings combed on a dish, screened
// through the word.
//
// A drop of ink on still water spreads as concentric rings; drag a comb
// through the dish and every ring is raked at the comb's teeth into the
// scalloped wave that marbling paper is known by. Here the rings are the ink,
// and the word is the paper it sizes: the rings are screened through the
// letterforms, so the word reads as marbled light and the scene shows
// everywhere else. A kick drops a fresh ring of ink at the centre; the mids
// stir the dish; a drop drags one more comb through, one tooth finer, and
// the whole figure rakes over. Light on nothing: only the rings inside the
// letters are drawn, over a faint sizing of the letter body.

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

function dropCount(r, t) {
  let n = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") n++; }
  return n;
}

// the rings are drawn to an offscreen and screened through the word, which is
// painted once per word/size change
const RINGS = 26, PTS = 72;
let plate = null, plateFor = "", plateW = 0, plateH = 0;
let dish = null, dishW = 0, dishH = 0;

// the angles' sine and cosine never change; only the combed radius does
const cosA = new Float32Array(PTS + 1), sinA = new Float32Array(PTS + 1), comb = new Float32Array(PTS + 1);
for (let p = 0; p <= PTS; p++) {
  const a = (p / PTS) * TAU;
  cosA[p] = Math.cos(a);
  sinA[p] = Math.sin(a);
}

function wordPlate(text, W, H) {
  if (plate && plateFor === text && plateW === W && plateH === H) return plate;
  plate = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(W, H) : Object.assign(document.createElement("canvas"), { width: W, height: H });
  const c = plate.getContext("2d");
  c.clearRect(0, 0, W, H);
  const px = Math.min(H * 0.62, (W * 0.92) / Math.max(1, text.length * 0.62));
  c.font = `${px}px ${FACE}`;
  c.textAlign = "center";
  c.textBaseline = "middle";
  c.fillStyle = "#fff";
  c.fillText(text, W / 2, H / 2);
  plateFor = text; plateW = W; plateH = H;
  return plate;
}

export default {
  name: "dead-type-marble",
  about: "suminagashi: ink rings combed on a dish — a kick drops fresh ink, the mids stir it, a drop rakes one finer comb through — screened through the letterforms so the word reads as marbled light",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const text = word();
    ctx.clearRect(0, 0, w, h);
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);
    const drops = dropCount(r, t);

    // the comb: its teeth are fixed positions raked through the dish, one
    // finer with each drop; the mids stir, each kick strokes a little, and a
    // drop drags the comb hard through the whole dish and lets it settle
    const teeth = 5 + (drops % 5);
    const combAngle = t * 0.08;                              // the comb turns slowly
    const combBeat = 0.10 * Math.pow(1 - c.phase, 3);
    const combDrop = d ? 0.34 * Math.exp(-d.age * 1.4) : 0;
    const amp = 0.035 + 0.12 * c.mid + combBeat + combDrop;

    // the rings: concentric, all raked by the same comb, breathing outward
    // like ink spreading on the dish
    const cx = w / 2, cy = h / 2;
    const maxR = Math.hypot(w, h) * 0.42;
    const spread = 1 + 0.025 * Math.sin(t * 0.35);

    if (!dish || dishW !== w || dishH !== h) {
      dish = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(w, h) : Object.assign(document.createElement("canvas"), { width: w, height: h });
      dishW = w; dishH = h;
    }
    const dc = dish.getContext("2d");
    dc.clearRect(0, 0, w, h);
    dc.lineJoin = "round";
    dc.lineCap = "round";

    // the young ring: the ink dropped on this beat, bright while it spreads
    const young = c.beat % RINGS;
    const youngGlow = Math.pow(1 - c.phase, 2);

    // all rings in one path at the base weight, then the young one again on top
    // the combed radius is the same for every ring at a given angle, so its
    // factor is computed once per frame and shared across the whole dish
    for (let p = 0; p <= PTS; p++) {
      const a = (p / PTS) * TAU;
      comb[p] = 1 + amp * Math.sin(teeth * a + combAngle);
    }

    dc.strokeStyle = "rgba(255,250,242,0.55)";
    dc.lineWidth = Math.max(1, h * 0.0016);
    dc.beginPath();
    for (let k = 0; k < RINGS; k++) {
      const rk = ((k + 1) / RINGS) * maxR * spread;
      for (let p = 0; p <= PTS; p++) {
        const rad = rk * comb[p];
        const x = cx + cosA[p] * rad;
        const y = cy + sinA[p] * rad;
        if (p === 0) dc.moveTo(x, y); else dc.lineTo(x, y);
      }
      dc.closePath();
    }
    dc.stroke();

    // the fresh drop: one ring drawn brighter and a touch thicker
    const rk = ((young + 1) / RINGS) * maxR * spread;
    dc.strokeStyle = `rgba(255,252,246,${(0.55 * youngGlow + 0.12).toFixed(3)})`;
    dc.lineWidth = Math.max(1, h * 0.0016) * (1 + 1.2 * youngGlow);
    dc.beginPath();
    for (let p = 0; p <= PTS; p++) {
      const rad = rk * comb[p];
      const x = cx + cosA[p] * rad;
      const y = cy + sinA[p] * rad;
      if (p === 0) dc.moveTo(x, y); else dc.lineTo(x, y);
    }
    dc.closePath();
    dc.stroke();

    // the word is the paper: screen the dish through the letterforms
    dc.globalCompositeOperation = "destination-in";
    dc.drawImage(wordPlate(text, w, h), 0, 0);
    dc.globalCompositeOperation = "source-over";

    // the letter body sizes faintly beneath, so the word holds between veins
    ctx.globalAlpha = 0.15;
    ctx.drawImage(wordPlate(text, w, h), 0, 0);
    ctx.globalAlpha = 1;
    ctx.drawImage(dish, 0, 0);
  },
};
