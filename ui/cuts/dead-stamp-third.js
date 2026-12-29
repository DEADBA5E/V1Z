// dead-stamp-third — the word as a broadcast lower-third.
//
// A clean lower-third sits near the bottom of the frame: the word on a thin
// rule, a small block that taps on the beat, and a tick that runs the length
// of the rule like the sweep of a deck. The drop drops the whole bar in — it
// slides down from the edge and lands with a small overshoot. The face is the
// mark; everything above the rule stays open to the scene.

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
  name: "dead-stamp-third",
  about: "the word as a broadcast lower-third: it sits on a thin rule with a beat-tapping block and a tick sweeping the rule; a drop drops the whole bar in",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();

    ctx.clearRect(0, 0, w, h);

    // the bar's resting line, a little above the foot
    const base = h * 0.8;
    // a drop drops the bar in: it slides from below and lands with an overshoot
    const drop = d && d.age < 0.9 ? Math.pow(1 - d.age / 0.9, 2) : 0;
    const settle = d && d.age < 0.55 ? Math.sin(Math.PI * Math.min(1, d.age / 0.55)) : 1;
    const slide = d ? (1 - settle) * h * 0.16 * Math.sin(Math.PI * Math.min(1, d.age / 0.55)) : 0;
    const y = base + slide;

    // the accent block taps on the beat
    const strike = Math.pow(1 - c.phase, 2);
    const block = h * 0.05;
    const margin = w * 0.08;
    const bx = margin, by = y - block * 0.5;

    // the word, left-aligned after the block, set to a clean height
    ctx.font = `100px ${FACE}`;
    const letters = [...text];
    const widths = letters.map((l) => ctx.measureText(l).width);
    const natural = widths.reduce((a, b) => a + b, 0);
    const cap = w * 0.72;
    const px = Math.min((cap / natural) * 100, h * 0.15);
    ctx.font = `${px}px ${FACE}`;
    const k = px / 100;
    const tw = natural * k;

    // the rule: a thin line from the block to the far side
    ctx.strokeStyle = `rgba(255,252,246,${0.5 + 0.3 * c.full})`;
    ctx.lineWidth = Math.max(1, h * 0.003);
    ctx.beginPath();
    ctx.moveTo(margin + block * 1.6, y);
    ctx.lineTo(w - margin, y);
    ctx.stroke();

    // the block
    ctx.fillStyle = `rgba(255,255,250,${0.55 + 0.45 * strike})`;
    ctx.fillRect(bx, by, block, block);

    // the word, sitting on the rule
    ctx.textBaseline = "alphabetic";
    ctx.textAlign = "left";
    ctx.fillStyle = `rgba(255,252,246,${0.78 + 0.2 * strike})`;
    const tx = margin + block * 1.9;
    let x = tx;
    for (let i = 0; i < letters.length; i++) { ctx.fillText(letters[i], x, y - block * 0.35); x += widths[i] * k; }

    // a tick sweeping the rule (the deck's sweep)
    const sweep = ((t * 0.35 + c.low * 0.4) % 1) * (w - 2 * margin) + margin;
    ctx.fillStyle = `rgba(255,255,250,${0.5 + 0.4 * strike})`;
    ctx.fillRect(sweep, y - h * 0.008, 2, h * 0.016);

    // the drop's overshoot ghost, fading above the bar
    if (drop > 0) {
      ctx.globalCompositeOperation = "lighter";
      ctx.strokeStyle = `rgba(255,250,244,${0.3 * drop})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(margin, y - h * 0.02);
      ctx.lineTo(w - margin, y - h * 0.02);
      ctx.stroke();
      ctx.globalCompositeOperation = "source-over";
    }
  },
};
