// dead-stamp-vertical — the word as film edge code.
//
// Down one side of the frame, like the printed edge of a film strip, the word
// runs vertically and scrolls past with sprocket holes and a KeyKode barcode
// of thin bars — the mark that tells you where you are in the reel. A short
// word is printed again and again down the strip; a long phrase runs the
// whole side once. The strip moves at the track's pace; a beat ticks the
// barcode along, and a drop races the strip as if the projector just sped up.
// The face is the one mark; the rest of the frame stays open to the scene.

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

const hash = (n) => { const x = Math.sin(n * 127.1) * 43758.5453; return x - Math.floor(x); };

export default {
  name: "dead-stamp-vertical",
  about: "the word as film edge code: it runs vertically down one side with sprocket holes and a KeyKode barcode, scrolling at the track's pace; a drop races the strip",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();

    ctx.clearRect(0, 0, w, h);

    // the strip on the right, a little in from the edge
    const stripW = w * 0.15;
    const sx = w - stripW;
    const run = 0.5 + 0.7 * c.full;                 // the reel's speed, in strip heights a second
    const race = d && d.age < beat ? 3.2 : 1;       // a drop races the strip
    const speed = run * race;

    // sprocket holes along the outer edge, moving with the strip
    const holeW = stripW * 0.14, holeH = holeW * 1.6, holeGap = holeH * 1.9;
    const scrollS = (t * speed * h) % holeGap;
    ctx.fillStyle = `rgba(255,250,240,${0.4 + 0.25 * c.high})`;
    ctx.beginPath();
    for (let yy = -holeGap + scrollS; yy < h + holeGap; yy += holeGap) {
      ctx.roundRect(w - holeW * 1.5, yy - holeH / 2, holeW, holeH, holeW / 2);
    }
    ctx.fill();

    // the word, vertical, scrolling with the strip; a short word repeats,
    // a long phrase runs the whole side once
    ctx.save();
    ctx.translate(sx + stripW * 0.28, 0);
    ctx.rotate(Math.PI / 2);
    ctx.textBaseline = "middle";
    ctx.textAlign = "center";
    ctx.font = `100px ${FACE}`;
    const tw100 = ctx.measureText(text).width;
    const isLong = text.length > 10;
    let fs = isLong ? 100 * ((h * 0.82) / tw100) : 100 * ((h * 0.3) / tw100);
    if (fs < 13) fs = 13;
    ctx.font = `${fs}px ${FACE}`;
    const tw = ctx.measureText(text).width;
    const lead = isLong ? tw + fs * 0.4 : tw + fs * 0.8;
    const scroll = (t * speed * h) % lead;
    const n = Math.ceil(h / lead) + 2;
    const phase = Math.pow(1 - c.phase, 2);
    ctx.fillStyle = `rgba(255,252,246,${0.6 + 0.22 * phase})`;
    for (let k = -1; k < n; k++) {
      const yy = k * lead - scroll + lead / 2;
      if (yy < -tw / 2 - lead || yy > h + tw / 2 + lead) continue;
      ctx.fillText(text, yy, 0);
    }
    ctx.restore();

    // the KeyKode barcode: thin bars that advance with the beat, near the foot
    const by = h * 0.9, bx = sx + stripW * 0.16, bw = stripW * 0.68;
    const cells = 12;
    const cell = bw / cells;
    const seed = Math.floor(c.beat / 2);
    ctx.fillStyle = `rgba(255,255,250,${0.5 + 0.3 * phase})`;
    ctx.beginPath();
    for (let i = 0; i < cells; i++) {
      if (hash(i * 13 + seed) < 0.55) ctx.fillRect(bx + i * cell, by - h * 0.018, cell * 0.5, h * 0.036);
    }
    ctx.fill();

    // a thin bright line where the print meets the frame
    ctx.fillStyle = "rgba(255,252,246,0.35)";
    ctx.fillRect(sx - 1, 0, 1, h);
  },
};
