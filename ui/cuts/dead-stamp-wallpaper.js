// dead-stamp-wallpaper — the word tiled on a lattice, drifting.
//
// The word is the motif of a wallpaper group: it repeats on a lattice, every
// other tile turned half round (a real two-fold rotation centre, the group
// p2), and the whole field drifts across the frame. The bass carries the
// lattice one way, the highs the other, and a drop runs the group's own
// symmetry — the field swings half round about its centre, back to a pattern
// you cannot tell from where it was. Light on nothing: only the thin letter
// strokes are drawn, so the scene fills every gap.

const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();
const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';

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

export default {
  name: "dead-stamp-wallpaper",
  about: "the word tiled on a lattice as a wallpaper group (p2): every other tile turned half round, the field drifting with the bands; a drop runs the group's half-turn symmetry",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();

    ctx.clearRect(0, 0, w, h);

    // how the lattice lies: columns and rows sized so the word stays legible
    ctx.font = `100px ${FACE}`;
    const letters = [...text];
    const widths = letters.map((l) => ctx.measureText(l).width);
    const natural = widths.reduce((a, b) => a + b, 0);
    const cols = text.length > 10 ? 2 : 3;
    const cellW = w / cols;
    const px = Math.min((cellW * 0.86) / natural * 100, h * 0.22);
    const k = px / 100;
    const tw = natural * k;
    const rows = 3;
    const cellH = h / rows;

    // the drift, carried by the bands
    const ox = ((t * (0.03 + 0.05 * c.low)) % cellW + cellW) % cellW;
    const oy = ((t * (0.02 + 0.05 * c.high)) % cellH + cellH) % cellH;

    // a drop swings the field half round about the centre (a symmetry of p2)
    const turn = d && d.age < 0.8 ? Math.sin(Math.PI * Math.min(1, d.age / 0.8)) * Math.PI : 0;

    ctx.save();
    ctx.translate(w / 2, h / 2);
    if (turn) ctx.rotate(turn);
    ctx.translate(-w / 2, -h / 2);

    ctx.font = `${px}px ${FACE}`;
    ctx.textBaseline = "middle";
    ctx.textAlign = "left";
    ctx.lineJoin = "round";
    const phase = Math.pow(1 - c.phase, 2);
    ctx.strokeStyle = `rgba(255,252,246,${0.4 + 0.2 * c.full + 0.22 * phase})`;
    ctx.lineWidth = Math.max(0.8, h * 0.003);

    for (let iy = -1; iy <= rows; iy++) {
      for (let ix = -1; ix <= cols; ix++) {
        const cx = ix * cellW + ox + cellW / 2 - tw / 2;
        const cy = iy * cellH + oy + cellH / 2;
        // every other tile is turned half round: a two-fold rotation centre
        const flip = (ix + iy) & 1;
        ctx.save();
        ctx.translate(cx + tw / 2, cy);
        if (flip) ctx.rotate(Math.PI);
        ctx.translate(-tw / 2, 0);
        let x = 0;
        for (let i = 0; i < letters.length; i++) {
          ctx.strokeText(letters[i], x, 0);
          x += widths[i] * k;
        }
        ctx.restore();
      }
    }
    ctx.restore();
  },
};
