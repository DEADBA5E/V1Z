// dead-gasket-gosper — the Gosper curve, the flowsnake: a hexagonal
// space-filling curve that grows a finer generation each phrase and turns
// slowly on its six-fold axis. The newest generation pops in bright while the
// older body settles; the lows fatten the line, a drop flashes the whole
// flowsnake. Light on nothing: only the curve.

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

const MAX = 4;
let curves = null;   // curves[o] = normalized polyline of the order-o Gosper curve

function build() {
  if (curves) return;
  const gen = (order) => {
    let s = "A";
    for (let i = 0; i < order; i++) {
      let out = "";
      for (const ch of s) {
        if (ch === "A") out += "A-B--B+A++AA+B-";
        else if (ch === "B") out += "+A-BB--B-A++A+B";
        else out += ch;
      }
      s = out;
    }
    let x = 0, y = 0, dir = 0;
    const raw = [[0, 0]];
    for (const ch of s) {
      if (ch === "A" || ch === "B") { x += Math.cos(dir); y += Math.sin(dir); raw.push([x, y]); }
      else if (ch === "+") dir += Math.PI / 3;
      else if (ch === "-") dir -= Math.PI / 3;
    }
    return raw;
  };
  curves = [];
  for (let o = 0; o <= MAX; o++) {
    const raw = gen(o);
    let minx = Infinity, maxx = -Infinity, miny = Infinity, maxy = -Infinity;
    for (const [x, y] of raw) { if (x < minx) minx = x; if (x > maxx) maxx = x; if (y < miny) miny = y; if (y > maxy) maxy = y; }
    const cx = (minx + maxx) / 2, cy = (miny + maxy) / 2;
    const sc = Math.max(maxx - minx, maxy - miny) || 1;
    curves.push(raw.map(([x, y]) => [(x - cx) / sc, (y - cy) / sc]));
  }
}

export default {
  name: "dead-gasket-gosper",
  about: "the Gosper flowsnake, a hexagonal space-filling curve growing a finer generation each phrase and turning slowly; the lows fatten it, a drop flashes it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    build();
    const d = lastDrop(r, t);

    // one generation every two bars over an 8-bar loop
    const cyc = (t / (8 * barLen(r))) % 1;
    const order = Math.max(0, Math.min(MAX, Math.floor(cyc * (MAX + 1))));
    const pop = 1 - ((cyc * (MAX + 1)) % 1);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.46;
    const ang = t * 0.12;                         // a slow six-fold turn
    const lw = 1.3 + 1.5 * c.low;

    ctx.clearRect(0, 0, w, h);
    ctx.lineJoin = "round";
    ctx.lineCap = "round";
    ctx.translate(cx, cy);
    ctx.rotate(ang);
    ctx.scale(S, S);

    // the previous, coarser generation, ghosted
    if (order > 0) {
      const prev = curves[order - 1];
      ctx.beginPath();
      ctx.moveTo(prev[0][0], prev[0][1]);
      for (let i = 1; i < prev.length; i++) ctx.lineTo(prev[i][0], prev[i][1]);
      ctx.strokeStyle = "rgba(255,252,246,0.16)";
      ctx.lineWidth = lw / S;
      ctx.stroke();
    }

    // the current generation, bright, popping as it lands
    const cur = curves[order];
    ctx.beginPath();
    ctx.moveTo(cur[0][0], cur[0][1]);
    for (let i = 1; i < cur.length; i++) ctx.lineTo(cur[i][0], cur[i][1]);
    const bright = 0.55 + 0.45 * (0.3 + 0.7 * c.full) + 0.3 * pop;
    ctx.strokeStyle = `rgba(255,255,252,${Math.min(1, bright)})`;
    ctx.lineWidth = (lw + 0.5) / S;
    ctx.stroke();

    // a drop flashes the whole flowsnake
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
