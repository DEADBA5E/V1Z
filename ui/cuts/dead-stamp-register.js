// dead-stamp-register — the word, printed out of register.
//
// A print laid down in three passes, each plate a little off the other — the
// word ghosts into three near-white copies, and only where they overlap is
// the mark solid. Around it the pressman's furniture: crop marks at the four
// corners and a registration cross. The bands pull the plates apart, and a
// drop snaps them into register — one clean word for an instant — before they
// drift again. Light on nothing: the scene shows everywhere but the thin
// letters and the marks.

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

export default {
  name: "dead-stamp-register",
  about: "the word printed in three passes, each plate a little off register — three near-white ghosts that only meet solid; the bands pull them apart, a drop snaps them into one clean word",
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
    const wide = w * 0.76, high = h * 0.36;
    const gap = 0.05;
    const strike = Math.pow(1 - c.phase, 2);

    // the plates: three passes at 120-degree directions, their offset the bands' pull
    let reg = 0;
    if (d && d.age < 1.2 * beat) reg = Math.pow(1 - d.age / (1.2 * beat), 3);
    const base = Math.max(2, w * 0.007) * (0.5 + 0.9 * c.full) * (1 - reg);
    const dirs = [0, TAU / 3, (2 * TAU) / 3];

    ctx.font = `100px ${FACE}`;
    const letters = [...text];
    const widths = letters.map((l) => ctx.measureText(l).width);
    const natural = widths.reduce((a, b) => a + b, 0) + gap * 100 * (letters.length - 1);
    const px = Math.min((wide / natural) * 100, high);
    ctx.font = `${px}px ${FACE}`;
    ctx.textBaseline = "middle";
    ctx.textAlign = "left";
    const k = px / 100;
    const startX = cx - (natural * k) / 2;

    const alphas = [0.5, 0.34, 0.34];
    for (let p = 0; p < 3; p++) {
      const dx = Math.cos(dirs[p]) * base + Math.sin(t * 0.7 + p * 2.1) * base * 0.3;
      const dy = Math.sin(dirs[p]) * base + Math.cos(t * 0.6 + p * 1.7) * base * 0.3;
      ctx.fillStyle = `rgba(255,252,246,${alphas[p] + (p === 0 ? 0.1 * strike : 0)})`;
      let x = startX + dx;
      for (let i = 0; i < letters.length; i++) { ctx.fillText(letters[i], x, cy + dy); x += (widths[i] + gap * 100) * k; }
    }

    // the furniture: crop marks at the four corners of the sheet
    const m = w * 0.06, L = w * 0.035;
    ctx.strokeStyle = `rgba(255,252,246,${0.3 + 0.15 * c.full})`;
    ctx.lineWidth = Math.max(1, h * 0.0022);
    ctx.beginPath();
    const corners = [[m, m], [w - m, m], [m, h - m], [w - m, h - m]];
    const sgn = [[1, 1], [-1, 1], [1, -1], [-1, -1]];
    for (let q = 0; q < 4; q++) {
      const [px0, py0] = corners[q];
      const [sx, sy] = sgn[q];
      ctx.moveTo(px0 - sx * L, py0); ctx.lineTo(px0 + sx * L, py0);
      ctx.moveTo(px0, py0 - sy * L); ctx.lineTo(px0, py0 + sy * L);
    }
    ctx.stroke();

    // the registration cross: a circle with a cross, top-left of the sheet
    const rx = m + L * 1.6, ry = m + L * 1.6, rr = L * 0.55;
    ctx.strokeStyle = `rgba(255,255,250,${0.4 + 0.2 * strike})`;
    ctx.beginPath();
    ctx.arc(rx, ry, rr, 0, TAU);
    ctx.moveTo(rx - rr * 1.5, ry); ctx.lineTo(rx + rr * 1.5, ry);
    ctx.moveTo(rx, ry - rr * 1.5); ctx.lineTo(rx, ry + rr * 1.5);
    ctx.stroke();
  },
};
