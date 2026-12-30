// dead-words-sand — the word as sand on a driven plate.
//
// The letters are grains of sand settled on a plate; the plate is driven by
// the track, so the grains tremble in place, the bass shaking them harder.
// Every beat the plate is struck and the grains jump a little; a drop throws
// them all into the air and they rain back into the letters. Light on
// nothing: only the grains are drawn, and the scene shows between them.

const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';
const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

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

// The grains: points sampled inside the word's tight bounding box, once per word.
let ptsFor = null, field = null;
function grains(text) {
  if (ptsFor === text && field) return field;
  const ref = 200;
  const cv = document.createElement("canvas");
  const c = cv.getContext("2d");
  c.font = `${ref}px ${FACE}`;
  const tw = Math.ceil(c.measureText(text).width) || 1;
  const th = Math.ceil(ref * 1.3);
  cv.width = tw; cv.height = th;
  c.font = `${ref}px ${FACE}`;
  c.textBaseline = "alphabetic";
  c.textAlign = "left";
  c.fillStyle = "#fff";
  c.fillText(text, 0, ref * 0.85);
  const d = c.getImageData(0, 0, tw, th).data;
  let minX = tw, minY = th, maxX = 0, maxY = 0;
  const list = [];
  for (let y = 0; y < th; y++) for (let x = 0; x < tw; x++) {
    if (d[(y * tw + x) * 4 + 3] > 128) { list.push([x, y]); if (x < minX) minX = x; if (x > maxX) maxX = x; if (y < minY) minY = y; if (y > maxY) maxY = y; }
  }
  const bw = Math.max(1, maxX - minX), bh = Math.max(1, maxY - minY);
  const N = 3200;
  const stride = Math.max(1, Math.floor(list.length / N));
  const pts = [];
  for (let i = 0; i < list.length; i += stride) {
    pts.push([(list[i][0] - minX) / bw, (list[i][1] - minY) / bh, hash(i), hash(i + 101)]);
  }
  ptsFor = text;
  field = { pts, bw, bh };
  return field;
}

export default {
  name: "dead-words-sand",
  about: "the word as sand on a driven plate: the grains tremble with the bass, jump on the beat, and a drop throws them up to rain back into the letters",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();
    ctx.clearRect(0, 0, w, h);

    const { pts: P, bw, bh } = grains(text);
    const targetW = w * 0.84, targetH = h * 0.44;
    const scale = Math.min(targetW / bw, targetH / bh);
    const boxW = bw * scale, boxH = bh * scale;
    const ox = w / 2 - boxW / 2, oy = h / 2 - boxH / 2;

    const strike = Math.pow(1 - c.phase, 2);
    const shake = boxH * (0.012 + 0.09 * c.low) * (1 + 0.6 * strike);
    const fall = 2 * beat;
    const s = Math.max(2, boxH * 0.022);

    const dust = [];
    for (let i = 0; i < P.length; i++) {
      const [u, v, h1, h2] = P[i];
      const tx = ox + u * boxW, ty = oy + v * boxH;
      let x, y;
      if (d && d.age < fall) {
        const k = d.age / fall;
        x = tx + (h1 - 0.5) * boxW * 0.34 * (1 - k);
        y = ty - boxH * 0.55 * (1 - k) * (1 - k) + (h2 - 0.5) * boxH * 0.22 * (1 - k);
      } else {
        x = tx + (h1 - 0.5) * shake * Math.sin(t * 14 + i * 1.3);
        y = ty + (h2 - 0.5) * shake * Math.sin(t * 11 + i * 1.7);
      }
      dust.push([x, y]);
    }

    // soft dust pass, then the grains, both batched into one path each
    ctx.beginPath();
    for (const [x, y] of dust) ctx.rect(x - s, y - s, s * 2.4, s * 2.4);
    ctx.fillStyle = "rgba(255,246,236,0.16)";
    ctx.fill();
    ctx.beginPath();
    for (const [x, y] of dust) ctx.rect(x - s * 0.5, y - s * 0.5, s, s);
    ctx.fillStyle = `rgba(255,252,246,${0.7 + 0.3 * c.full})`;
    ctx.fill();
  },
};
