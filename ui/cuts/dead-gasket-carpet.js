// dead-gasket-carpet — the Sierpinski carpet, a square punched with holes,
// each cell punched with eight smaller holes, drawn as line art over the scene.
//
// The carpet carves itself: holes are punched one by one, the big central hole
// first, then the eight, then the sixty-four, in a steady sweep that the mids
// drive — louder mids, faster drilling. Each fresh hole flashes and settles.
// A drop punches the whole carpet at once, bright, then lets it relax. Light on
// nothing: only the square outlines, so the scene shows through every hole.

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats), bar = find(bars);
  const e = r.energy, hz = e.hz;
  const at = (tt) => {
    const u = Math.max(0, Math.min(e.full.length - 1, tt * hz));
    const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
    return (arr) => arr[i] + (arr[j] - arr[i]) * f;
  };
  return { beat: b, bar, mid: at(t)(e.mid), full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const beatLen = (r) => 60 / r.bpm;
const barLen = (r) => 4 * beatLen(r);

const MAX = 4;
let holes = null;   // holes[l] = [[x, y, s], ...] for level l (1..MAX), s the side
let order = null;   // every hole flattened in carve order, biggest first
let total = 0;

function build() {
  if (order) return;
  holes = Array.from({ length: MAX + 1 }, () => []);
  (function recurse(x, y, size, level) {
    if (level === 0) return;
    const s = size / 3;
    holes[level].push([x + s, y + s, s]);
    for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) {
      if (i === 1 && j === 1) continue;
      recurse(x + i * s, y + j * s, s, level - 1);
    }
  })(0, 0, 1, MAX);
  // carve order: biggest holes first, then within a size, top-to-bottom, left-to-right
  order = [];
  for (let l = 1; l <= MAX; l++) {
    const sorted = holes[l].slice().sort((a, b) => (a[1] - b[1]) || (a[0] - b[0]));
    order.push(...sorted);
  }
  total = order.length;
}

export default {
  name: "dead-gasket-carpet",
  about: "the Sierpinski carpet: a square punched with holes, carving itself deepest-first as the mids drill; a drop punches the whole carpet bright",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    build();
    const d = lastDrop(r, t);

    // carve over a 16-bar loop, the mids adding to the speed, so the depth
    // rides the track and the carpet is always either drilling or freshly cut
    const cyc = (t / (16 * barLen(r))) % 1;
    const carve = Math.floor(Math.pow(cyc, 0.7) * total);
    const fresh = 8;                       // the most recent holes, bright

    const S = Math.min(w, h) * 0.92;
    const cx = (w - S) / 2, cy = (h - S) / 2;

    ctx.clearRect(0, 0, w, h);
    ctx.lineJoin = "round";
    ctx.translate(cx, cy);
    ctx.scale(S, S);

    // the outer square, faint
    ctx.beginPath();
    ctx.rect(0, 0, 1, 1);
    ctx.strokeStyle = "rgba(255,252,246,0.28)";
    ctx.lineWidth = 1.2 / S;
    ctx.stroke();

    // the settled holes, even and faint
    ctx.beginPath();
    for (let i = 0; i < Math.max(0, carve - fresh); i++) {
      const [x, y, s] = order[i];
      ctx.rect(x, y, s, s);
    }
    ctx.strokeStyle = "rgba(255,252,246,0.34)";
    ctx.lineWidth = 1 / S;
    ctx.stroke();

    // the freshest holes, bright, fading as they age
    ctx.beginPath();
    for (let i = Math.max(0, carve - fresh); i < carve; i++) {
      const [x, y, s] = order[i];
      ctx.rect(x, y, s, s);
    }
    ctx.strokeStyle = `rgba(255,255,252,${0.55 + 0.4 * c.mid})`;
    ctx.lineWidth = 1.3 / S;
    ctx.stroke();

    // a drop: the whole carpet punched bright for a beat
    if (d && d.age < 0.9 * beatLen(r)) {
      const flash = Math.max(0, 1 - d.age / (0.9 * beatLen(r)));
      ctx.beginPath();
      for (const [x, y, s] of order) ctx.rect(x, y, s, s);
      ctx.strokeStyle = `rgba(255,255,250,${0.9 * flash})`;
      ctx.lineWidth = 1.6 / S;
      ctx.stroke();
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
  },
};
