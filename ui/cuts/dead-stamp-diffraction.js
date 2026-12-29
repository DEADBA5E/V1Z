// dead-stamp-diffraction — the word as a stencil aperture, diffracting.
//
// The word is cut out of a plate and lit from behind: a small sharp mark at
// the centre, and around it the light the plate actually throws — its
// Fraunhofer diffraction, the far field of every slit in the stencil summed
// as sincs, squared, with the central order removed. The bands swell and turn
// the pattern; a drop strikes the plate and the lobes fly out and settle.
// Light on nothing: the scene shows through all the dark between the lobes.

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

// the diffraction pattern of the word, computed once and cached
const AW = 160, AH = 64, G = 140, UMAX = 30;
let diffCanvas = null, diffKey = null;

function diffraction(text) {
  const key = text;
  if (diffCanvas && diffKey === key) return diffCanvas;

  // the aperture: the word cut in a plate, white where it is open
  const ap = (typeof OffscreenCanvas === "function" ? new OffscreenCanvas(AW, AH) : Object.assign(document.createElement("canvas"), { width: AW, height: AH }));
  const a = ap.getContext("2d");
  a.clearRect(0, 0, AW, AH);
  const letters = [...text];
  a.font = `100px ${FACE}`;
  const widths = letters.map((l) => a.measureText(l).width);
  const natural = widths.reduce((x, y) => x + y, 0) + 0.05 * 100 * (letters.length - 1);
  const px = Math.min((AW * 0.55 / natural) * 100, AH * 0.72);
  a.font = `${px}px ${FACE}`;
  a.textBaseline = "middle";
  a.textAlign = "left";
  a.fillStyle = "#fff";
  const k = px / 100;
  let x = (AW - natural * k) / 2;
  for (let i = 0; i < letters.length; i++) { a.fillText(letters[i], x, AH / 2); x += (widths[i] + 0.05 * 100) * k; }

  // the slits: runs of open pixels, one per row
  const pxData = a.getImageData(0, 0, AW, AH).data;
  const slits = [];
  for (let y = 0; y < AH; y++) {
    let run = -1;
    for (let x = 0; x <= AW; x++) {
      const on = x < AW && pxData[(y * AW + x) * 4 + 3] > 128;
      if (on && run < 0) run = x;
      if (!on && run >= 0) { slits.push({ cx: (run + x) / 2, w: x - run, cy: y }); run = -1; }
    }
  }

  // the far field: each slit diffracts as a sinc, summed and squared
  const img = (typeof OffscreenCanvas === "function" ? new OffscreenCanvas(G, G) : Object.assign(document.createElement("canvas"), { width: G, height: G }));
  const c = img.getContext("2d");
  const out = c.createImageData(G, G);
  const data = out.data;
  const max = new Float64Array(1);
  // first pass: amplitude at every sample
  const amp = new Float64Array(G * G);
  const sinc = (v) => (v === 0 ? 1 : Math.sin(v) / v);
  for (let j = 0; j < G; j++) {
    const v = ((j - G / 2) / G) * 2 * UMAX;
    const sh = sinc(Math.PI * v / AH);   // slit height is one pixel
    for (let i = 0; i < G; i++) {
      const u = ((i - G / 2) / G) * 2 * UMAX;
      let re = 0, im = 0;
      for (let s = 0; s < slits.length; s++) {
        const sl = slits[s];
        const sw = Math.PI * u * (sl.w / AW);
        const a2 = sinc(sw) * sh * (sl.w / AW);
        const ph = -2 * Math.PI * (u * sl.cx / AW + v * sl.cy / AH);
        re += a2 * Math.cos(ph);
        im += a2 * Math.sin(ph);
      }
      const m = re * re + im * im;
      amp[j * G + i] = m;
      if (m > max[0]) max[0] = m;
    }
  }
  // second pass: map to brightness on a log scale (as a Fraunhofer plate is
  // read), and drop the central order
  const scale = max[0] > 0 ? 1 / max[0] : 1;
  const gain = 120;
  const norm = Math.log1p(gain);
  for (let j = 0; j < G; j++) {
    for (let i = 0; i < G; i++) {
      const dx = i - G / 2, dy = j - G / 2;
      const dc = dx * dx + dy * dy < 9 ? 0 : 1;         // the central order, removed
      const rel = amp[j * G + i] * scale;
      let v = (Math.log1p(rel * gain) / norm) * 255 * dc;
      if (v > 255) v = 255;
      const o = (j * G + i) * 4;
      data[o] = 255; data[o + 1] = 255; data[o + 2] = 255; data[o + 3] = v;
    }
  }
  c.putImageData(out, 0, 0);
  diffCanvas = img;
  diffKey = key;
  return img;
}

export default {
  name: "dead-stamp-diffraction",
  about: "the word as a stencil aperture: a small sharp mark at the centre and, around it, its true Fraunhofer diffraction — the far field of every slit in the stencil summed and squared; the bands swell and turn it, a drop strikes the plate",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();

    ctx.clearRect(0, 0, w, h);

    const img = diffraction(text);
    const cx = w / 2, cy = h / 2;
    const strike = Math.pow(1 - c.phase, 3);
    const dropIn = d && d.age < 2 * beat ? Math.pow(1 - d.age / (2 * beat), 2) : 0;
    const pulse = 1 + 0.22 * c.full + 0.3 * dropIn;
    const size = Math.min(w, h) * (0.82 + 0.14 * c.full) * pulse;
    const rot = t * 0.06 + c.low * 0.6;

    ctx.globalCompositeOperation = "lighter";
    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(rot);
    ctx.globalAlpha = 0.66 + 0.2 * c.high + 0.15 * dropIn;
    ctx.drawImage(img, -size / 2, -size / 2, size, size);
    ctx.restore();
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = "source-over";

    // the aperture itself: a small sharp word at the centre
    const letters = [...text];
    ctx.font = `100px ${FACE}`;
    const widths = letters.map((l) => ctx.measureText(l).width);
    const natural = widths.reduce((x, y) => x + y, 0) + 0.05 * 100 * (letters.length - 1);
    const px = Math.min((w * 0.18 / natural) * 100, h * 0.13);
    ctx.font = `${px}px ${FACE}`;
    ctx.textBaseline = "middle";
    ctx.textAlign = "left";
    const k = px / 100;
    let x = cx - (natural * k) / 2;
    ctx.fillStyle = `rgba(255,252,246,${0.9 + 0.1 * strike})`;
    for (let i = 0; i < letters.length; i++) { ctx.fillText(letters[i], x, cy); x += (widths[i] + 0.05 * 100) * k; }
  },
};
