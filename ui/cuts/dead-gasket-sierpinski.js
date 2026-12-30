// dead-gasket-sierpinski — the Sierpinski gasket, a triangle that keeps its
// three corners and removes the middle, drawn as nested lines over the scene.
//
// The gasket draws itself over and over: each phrase it grows a new level of
// triangles (the newest, smallest level pops in bright while the older levels
// settle), and each drop throws it back to the bare outline to start again.
// The lows breathe the whole figure; the full band lifts the newest level's
// flash. Light on nothing: only the triangle edges, so the scene shows through.

const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz;
  const at = (tt) => {
    const u = Math.max(0, Math.min(e.full.length - 1, tt * hz));
    const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
    return (arr) => arr[i] + (arr[j] - arr[i]) * f;
  };
  return { beat: b, phase, bar, low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const beatLen = (r) => 60 / r.bpm;
const barLen = (r) => 4 * beatLen(r);

// The gasket as triangles grouped by level: level 0 is the one big triangle,
// level k the 3^k triangles of the k-th subdivision. Built once, in unit
// coordinates (apex up, circumradius 1), then mapped to the screen.
const MAX = 7;
let byLevel = null;

function build() {
  if (byLevel) return byLevel;
  const S3 = Math.sqrt(3) / 2;                 // cos 30deg
  const apex = [0, -1], bl = [-S3, 0.5], br = [S3, 0.5];
  byLevel = [[[apex, bl, br]]];
  let cur = [[apex, bl, br]];
  for (let k = 1; k <= MAX; k++) {
    const next = [];
    for (const [a, b, c] of cur) {
      const ab = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
      const bc = [(b[0] + c[0]) / 2, (b[1] + c[1]) / 2];
      const ca = [(c[0] + a[0]) / 2, (c[1] + a[1]) / 2];
      next.push([a, ab, ca], [ab, b, bc], [ca, bc, c]);
    }
    byLevel.push(next);
    cur = next;
  }
  return byLevel;
}

export default {
  name: "dead-gasket-sierpinski",
  about: "the Sierpinski gasket: nested triangles drawing themselves a level each phrase, newest popping bright; a drop throws it back to the outline to start again",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const levels = build();
    const d = lastDrop(r, t);
    // one full draw every 8 bars: the gasket grows a level as the cycle turns,
    // so it is always either growing or freshly complete
    const cyc = (t / (8 * barLen(r))) % 1;
    const level = Math.max(0, Math.min(MAX, Math.floor(cyc * (MAX + 1))));

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.46;
    const breathe = 1 + 0.025 * c.low;
    const pop = 1 - ((cyc * (MAX + 1)) % 1);   // 1 right when a level lands

    ctx.clearRect(0, 0, w, h);
    ctx.lineJoin = "round";
    ctx.lineCap = "round";
    ctx.translate(cx, cy);
    ctx.scale(S * breathe, S * breathe);

    // settled levels, faint and even
    ctx.beginPath();
    for (let k = 0; k < level; k++) {
      for (const [a, b, cc] of levels[k]) { ctx.moveTo(a[0], a[1]); ctx.lineTo(b[0], b[1]); ctx.lineTo(cc[0], cc[1]); ctx.lineTo(a[0], a[1]); }
    }
    ctx.strokeStyle = "rgba(255,252,246,0.30)";
    ctx.lineWidth = 1 / S;
    ctx.stroke();

    // the newest level, bright, popping as it lands
    ctx.beginPath();
    for (const [a, b, cc] of levels[level]) { ctx.moveTo(a[0], a[1]); ctx.lineTo(b[0], b[1]); ctx.lineTo(cc[0], cc[1]); ctx.lineTo(a[0], a[1]); }
    const bright = 0.55 + 0.45 * (0.4 + 0.6 * c.full) + 0.35 * pop;
    ctx.strokeStyle = `rgba(255,255,252,${Math.min(1, bright)})`;
    ctx.lineWidth = 1.3 / S;
    ctx.stroke();

    // a drop: a full bright flash of the whole gasket for a beat
    if (d && d.age < 0.9 * beatLen(r)) {
      const flash = Math.max(0, 1 - d.age / (0.9 * beatLen(r)));
      ctx.beginPath();
      for (let k = 0; k <= level; k++) {
        for (const [a, b, cc] of levels[k]) { ctx.moveTo(a[0], a[1]); ctx.lineTo(b[0], b[1]); ctx.lineTo(cc[0], cc[1]); ctx.lineTo(a[0], a[1]); }
      }
      ctx.strokeStyle = `rgba(255,255,250,${0.85 * flash})`;
      ctx.lineWidth = 1.6 / S;
      ctx.stroke();
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
  },
};
