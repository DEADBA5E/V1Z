// dead-stamp-halftone — the word printed as a halftone.
//
// The word is not inked solid: it is printed as a halftone screen, a grid of
// dots whose size carries the ink — small where the letter is thin, large
// where it is heavy. The screen is angled, and the bands turn the angle the
// way a pressman turns his screen; a drop snaps it a quarter turn, and the
// whole mark moirés for an instant. Light on nothing: only the dots are
// drawn, so the scene fills every gap between them.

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

// the word's ink coverage, cached per word and box
let cov = null, covKey = null, covMeta = null;
function coverage(text, wide, high, gap) {
  const key = `${text}|${wide.toFixed(0)}|${high.toFixed(0)}`;
  if (cov && covKey === key) return cov;
  const mask = (typeof OffscreenCanvas === "function" ? new OffscreenCanvas(wide, high) : Object.assign(document.createElement("canvas"), { width: wide, height: high }));
  const m = mask.getContext("2d");
  m.clearRect(0, 0, wide, high);
  m.font = `100px ${FACE}`;
  const letters = [...text];
  const widths = letters.map((l) => m.measureText(l).width);
  const natural = widths.reduce((a, b) => a + b, 0) + gap * 100 * (letters.length - 1);
  const px = Math.min((wide / natural) * 100, high);
  m.font = `${px}px ${FACE}`;
  m.textBaseline = "middle";
  m.textAlign = "left";
  m.fillStyle = "#fff";
  const k = px / 100;
  let x = (wide - natural * k) / 2;
  for (let i = 0; i < letters.length; i++) { m.fillText(letters[i], x, high / 2); x += (widths[i] + gap * 100) * k; }
  const data = m.getImageData(0, 0, wide, high).data;
  covMeta = { w: wide, h: high };
  cov = data;
  covKey = key;
  return data;
}

export default {
  name: "dead-stamp-halftone",
  about: "the word printed as a halftone: a grid of dots whose size carries the ink, the screen angled and turned by the bands; a drop snaps the screen a quarter turn and the mark moirés",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2, cy = h / 2;
    const wide = w * 0.8, high = h * 0.42;
    const gap = 0.05;
    const data = coverage(text, wide, high, gap);
    const Mw = covMeta.w, Mh = covMeta.h;

    // the screen: spacing and angle
    const dsp = Math.max(6, Math.min(w, h) * 0.02);
    const strike = Math.pow(1 - c.phase, 2);
    let theta = 0.4 + t * 0.04 + c.low * 0.5;
    // a drop snaps the screen a quarter turn, easing back
    if (d && d.age < 0.9 * beat) theta += (Math.PI / 2) * Math.pow(1 - d.age / (0.9 * beat), 2);

    const rMax = dsp * (0.54 + 0.06 * strike);
    const cosT = Math.cos(theta), sinT = Math.sin(theta);

    // a faint outline so the word is readable between the dots
    const letters = [...text];
    ctx.font = `100px ${FACE}`;
    const widths = letters.map((l) => ctx.measureText(l).width);
    const natural = widths.reduce((a, b) => a + b, 0) + gap * 100 * (letters.length - 1);
    const px = Math.min((wide / natural) * 100, high);
    ctx.font = `${px}px ${FACE}`;
    ctx.textBaseline = "middle";
    ctx.textAlign = "left";
    ctx.lineJoin = "round";
    const k = px / 100;
    ctx.strokeStyle = "rgba(255,252,246,0.14)";
    ctx.lineWidth = Math.max(1, h * 0.002);
    let ox = cx - (natural * k) / 2;
    for (let i = 0; i < letters.length; i++) { ctx.strokeText(letters[i], ox, cy); ox += (widths[i] + gap * 100) * k; }

    // the dots, one path
    ctx.fillStyle = `rgba(255,252,246,${0.82 + 0.14 * c.full})`;
    ctx.beginPath();
    const x0 = cx - wide / 2, y0 = cy - high / 2;
    const nx = Math.ceil(wide / dsp), ny = Math.ceil(high / dsp);
    for (let gy = 0; gy <= ny; gy++) {
      for (let gx = 0; gx <= nx; gx++) {
        // grid point in unrotated coords, then the screen turned about the centre
        const gxx = gx * dsp - wide / 2;
        const gyy = gy * dsp - high / 2;
        const rx = gxx * cosT - gyy * sinT;
        const ry = gxx * sinT + gyy * cosT;
        const X = rx + wide / 2, Y = ry + high / 2;
        if (X < -dsp || X > wide + dsp || Y < -dsp || Y > high + dsp) continue;
        const mi = Math.max(0, Math.min(Mw - 1, Math.round(X)));
        const mj = Math.max(0, Math.min(Mh - 1, Math.round(Y)));
        const a = data[(mj * Mw + mi) * 4 + 3] / 255;
        if (a < 0.03) continue;
        const rad = rMax * Math.sqrt(a);
        if (rad < 0.4) continue;
        const px2 = cx - wide / 2 + X, py2 = cy - high / 2 + Y;
        ctx.moveTo(px2 + rad, py2);
        ctx.arc(px2, py2, rad, 0, TAU);
      }
    }
    ctx.fill();
  },
};
