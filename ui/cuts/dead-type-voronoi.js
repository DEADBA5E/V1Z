// dead-type-voronoi — the word shattered into Voronoi cells: each letter is a
// pane of glass that the kick cracks further and a drop blows apart.
//
// A Voronoi diagram is the partition of a plane around a set of seeds: every
// point belongs to its nearest seed, and the cells it cuts are the glass a
// window breaks into. Here the word is the window: seeds are scattered over
// the letterforms and each cell is a shard, faceted its own brightness and
// drifted a little from true. The kick sends a crack through (the shards step
// apart), and a drop re-shatters the glass with a fresh set of seeds and a
// burst that throws the shards wide before they settle back. Light on
// nothing: only the shards of the word are drawn, the scene shows through
// the cracks.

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

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

// the word mask and the shard plate live offscreen at low resolution; the
// per-frame work is one nearest-seed pass over the mask plus one blit
const GW = 240, GH = 135, SEEDS = 30;
let mask = null, maskFor = "";
let plate = null, plateCtx = null, platePix = null;

function wordMask(text) {
  if (mask && maskFor === text) return mask;
  const cv = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(GW, GH) : Object.assign(document.createElement("canvas"), { width: GW, height: GH });
  const c = cv.getContext("2d", { willReadFrequently: true });
  const px = Math.min(GH * 0.62, (GW * 0.92) / Math.max(1, text.length * 0.62));
  c.font = `${px}px ${FACE}`;
  c.textAlign = "center";
  c.textBaseline = "middle";
  c.fillStyle = "#fff";
  c.fillText(text, GW / 2, GH / 2);
  mask = c.getImageData(0, 0, GW, GH).data;
  maskFor = text;
  return mask;
}

export default {
  name: "dead-type-voronoi",
  about: "the word shattered into Voronoi shards: each cell is faceted and drifted from true, the kick sends a crack through, a drop re-shatters the glass",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const text = word();
    ctx.clearRect(0, 0, w, h);
    const d = lastDrop(r, t);
    const drops = dropCount(r, t);

    const M = wordMask(text);
    if (!plate) {
      plate = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(GW, GH) : Object.assign(document.createElement("canvas"), { width: GW, height: GH });
      plateCtx = plate.getContext("2d");
      platePix = plateCtx.createImageData(GW, GH);
    }

    // the seeds: scattered over the word's band, re-rolled on each drop and
    // drifting slowly between, each with its own shard offset and facet tone
    const bandX0 = GW * 0.08, bandX1 = GW * 0.92;
    const bandY0 = GH * 0.20, bandY1 = GH * 0.80;
    const sx = new Float32Array(SEEDS), sy = new Float32Array(SEEDS);
    const ox = new Float32Array(SEEDS), oy = new Float32Array(SEEDS);
    const tone = new Float32Array(SEEDS);
    for (let i = 0; i < SEEDS; i++) {
      sx[i] = bandX0 + hash(i * 3 + drops * 97 + 1) * (bandX1 - bandX0) + 1.4 * Math.sin(t * 0.45 + i * 1.7);
      sy[i] = bandY0 + hash(i * 5 + drops * 131 + 2) * (bandY1 - bandY0) + 1.1 * Math.sin(t * 0.55 + i * 2.3);
      ox[i] = (hash(i * 11 + drops * 53 + 3) - 0.5) * 9;
      oy[i] = (hash(i * 13 + drops * 71 + 4) - 0.5) * 7;
      tone[i] = 0.55 + 0.40 * hash(i * 17 + drops * 29 + 5);
    }

    // how far the shards stand apart: a hair of crack at rest, a step on the
    // kick, and a burst that throws them wide on a drop before they settle
    const kick = Math.pow(1 - c.phase, 2);
    const burst = d ? Math.exp(-d.age * 1.6) : 0;
    const spread = 0.55 + 0.45 * kick + 1.4 * burst;

    const px = platePix.data;
    px.fill(0);
    let lit = 0;
    for (let gy = 0; gy < GH; gy++) {
      for (let gx = 0; gx < GW; gx++) {
        const mi = (gy * GW + gx) * 4;
        const a = M[mi + 3];
        if (a < 40) continue;
        // nearest seed
        let best = 0, bd = Infinity;
        for (let i = 0; i < SEEDS; i++) {
          const dx = gx - sx[i], dy = gy - sy[i];
          const dist = dx * dx + dy * dy;
          if (dist < bd) { bd = dist; best = i; }
        }
        const tx = Math.round(gx + ox[best] * spread);
        const ty = Math.round(gy + oy[best] * spread);
        if (tx < 0 || tx >= GW || ty < 0 || ty >= GH) continue;
        const o = (ty * GW + tx) * 4;
        const alpha = (a / 255) * tone[best];
        if (alpha > px[o + 3]) {
          px[o] = 255; px[o + 1] = 250; px[o + 2] = 242; px[o + 3] = Math.min(255, alpha * 255);
          lit++;
        }
      }
    }
    plateCtx.putImageData(platePix, 0, 0);
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(plate, 0, 0, w, h);
  },
};
