// dead-gasket-dragon — the Heighway dragon curve, a strip folded in half over
// and over until it is a dragon. Drawn as one folded ribbon: each phrase folds
// it once more, the previous, simpler fold hanging behind it as a ghost, and
// the newest fold flashes as it lands. The lows fatten the ribbon; a drop folds
// it several times at once, bright. Light on nothing: only the ribbon.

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
  return { beat: b, bar, low: at(t)(e.low), full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const beatLen = (r) => 60 / r.bpm;
const barLen = (r) => 4 * beatLen(r);

const MAX = 12;
let curves = null;   // curves[o] = normalized polyline [[x,y],...] of the order-o dragon

function build() {
  if (curves) return;
  const TAU = Math.PI * 2;
  const gen = (order) => {
    let s = "FX";
    for (let i = 0; i < order; i++) {
      let out = "";
      for (const ch of s) {
        if (ch === "X") out += "X+YF+";
        else if (ch === "Y") out += "-FX-Y";
        else out += ch;
      }
      s = out;
    }
    let x = 0, y = 0, dir = 0;
    const pts = [[0, 0]];
    for (const ch of s) {
      if (ch === "F") { x += Math.cos(dir); y += Math.sin(dir); pts.push([x, y]); }
      else if (ch === "+") dir += Math.PI / 2;
      else if (ch === "-") dir -= Math.PI / 2;
    }
    return pts;
  };
  curves = [];
  for (let o = 0; o <= MAX; o++) {
    const pts = gen(o);
    let minx = Infinity, maxx = -Infinity, miny = Infinity, maxy = -Infinity;
    for (const [x, y] of pts) { if (x < minx) minx = x; if (x > maxx) maxx = x; if (y < miny) miny = y; if (y > maxy) maxy = y; }
    const cx = (minx + maxx) / 2, cy = (miny + maxy) / 2;
    const sc = Math.max(maxx - minx, maxy - miny) || 1;
    curves.push(pts.map(([x, y]) => [(x - cx) / sc, (y - cy) / sc]));
  }
}

export default {
  name: "dead-gasket-dragon",
  about: "the Heighway dragon: a strip folded in half once each phrase until it is a dragon, the previous fold ghosting behind; the lows fatten it, a drop folds it several times",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    build();
    const d = lastDrop(r, t);

    // one fold per half-bar over an 8-bar loop, so it folds 0..12 and restarts
    const cyc = (t / (8 * barLen(r))) % 1;
    const order = Math.max(0, Math.min(MAX, Math.floor(cyc * (MAX + 1))));
    const pop = 1 - ((cyc * (MAX + 1)) % 1);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.46;
    const lw = 1.4 + 1.6 * c.low;

    ctx.clearRect(0, 0, w, h);
    ctx.lineJoin = "round";
    ctx.lineCap = "round";
    ctx.translate(cx, cy);
    ctx.scale(S, S);

    // the previous, simpler fold, ghosted behind the current one
    if (order > 0) {
      const prev = curves[order - 1];
      ctx.beginPath();
      ctx.moveTo(prev[0][0], prev[0][1]);
      for (let i = 1; i < prev.length; i++) ctx.lineTo(prev[i][0], prev[i][1]);
      ctx.strokeStyle = "rgba(255,252,246,0.18)";
      ctx.lineWidth = lw / S;
      ctx.stroke();
    }

    // the current fold, bright, popping as it lands
    const cur = curves[order];
    ctx.beginPath();
    ctx.moveTo(cur[0][0], cur[0][1]);
    for (let i = 1; i < cur.length; i++) ctx.lineTo(cur[i][0], cur[i][1]);
    const bright = 0.55 + 0.45 * (0.3 + 0.7 * c.full) + 0.3 * pop;
    ctx.strokeStyle = `rgba(255,255,252,${Math.min(1, bright)})`;
    ctx.lineWidth = (lw + 0.5) / S;
    ctx.stroke();

    // a drop folds several orders at once: the whole ribbon flashes bright
    if (d && d.age < 0.9 * beatLen(r)) {
      const flash = Math.max(0, 1 - d.age / (0.9 * beatLen(r)));
      ctx.beginPath();
      ctx.moveTo(cur[0][0], cur[0][1]);
      for (let i = 1; i < cur.length; i++) ctx.lineTo(cur[i][0], cur[i][1]);
      ctx.strokeStyle = `rgba(255,255,250,${0.9 * flash})`;
      ctx.lineWidth = (lw + 1.2) / S;
      ctx.stroke();
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
  },
};
