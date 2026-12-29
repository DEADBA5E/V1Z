// dead-stamp-watermark — the word as a genuine paper watermark.
//
// A watermark is not ink: it is the paper itself, a little thinner where the
// wire pressed, and you only see it when the light passes through. The word
// sits in the frame as a faint density change, and a slow sheet of light
// sweeps across it — where the light is, the letters come up; away from it
// they fall back to a ghost. The bands carry the light, a beat gives it a
// glint. Light on nothing: the mark is a shading of the scene, never a solid.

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

// set the word to fill `wide` x `high` with tracking `gap` (ems), centred on (cx, cy)
function set(ctx, text, cx, cy, wide, high, gap, paint) {
  ctx.font = `100px ${FACE}`;
  const letters = [...text];
  const widths = letters.map((l) => ctx.measureText(l).width);
  const natural = widths.reduce((a, b) => a + b, 0) + gap * 100 * (letters.length - 1);
  const px = Math.min((wide / natural) * 100, high);
  ctx.font = `${px}px ${FACE}`;
  ctx.textBaseline = "middle";
  ctx.textAlign = "left";
  const k = px / 100;
  let x = cx - (natural * k) / 2;
  for (let i = 0; i < letters.length; i++) { paint(letters[i], x, cy); x += (widths[i] + gap * 100) * k; }
}

export default {
  name: "dead-stamp-watermark",
  about: "the word as a paper watermark: a density change in the sheet, read only where a slow sheet of light passes over it — the letters come up in the light and fall back to a ghost away from it",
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
    const wide = w * 0.84, high = h * 0.4;
    const gap = 0.05;
    // the sheet sways and breathes in the light
    const sway = Math.sin(t * 0.24) * w * 0.012 + Math.sin(t * 0.09) * w * 0.006;
    const breathe = 1 + 0.02 * Math.sin(t * 0.31) + 0.03 * c.full;
    const x = cx + sway;
    const y = cy + Math.sin(t * 0.13) * h * 0.01;

    // the light: a sheet crossing the frame along the diagonal, carried by the bands
    const band = c.full * 0.75 + c.low * 0.25;
    const sweep = ((t * 0.11 + band * 1.3) % 1.6) - 0.3; // a moving centre, in frame units
    // a glint on the beat
    const strike = Math.pow(1 - c.phase, 3);
    const dage = d && d.age < 4 * beat ? Math.pow(1 - d.age / (4 * beat), 2) : 0;

    // the watermark is a gradient of the sheet's density, brightest under the light
    const g = ctx.createLinearGradient(x - w * 0.6, y - h * 0.6, x + w * 0.6, y + h * 0.6);
    const base = 0.07;
    const peak = 0.5 + 0.14 * strike + 0.3 * dage;
    // density: a broad band of light with soft shoulders
    for (let s = 0; s <= 8; s++) {
      const pos = s / 8;
      const dist = pos - sweep;
      const a = base + peak * Math.exp(-dist * dist * 14);
      g.addColorStop(pos, `rgba(255,252,246,${Math.min(1, a)})`);
    }
    ctx.fillStyle = g;
    set(ctx, text, x, y, wide * breathe, high * breathe, gap, (l, lx, ly) => ctx.fillText(l, lx, ly));

    // the faint relief of the sheet: a slightly brighter copy nudged toward the light
    ctx.fillStyle = "rgba(255,255,250,0.05)";
    set(ctx, text, x - 1.2, y - 1.2, wide * breathe, high * breathe, gap, (l, lx, ly) => ctx.fillText(l, lx, ly));
  },
};
