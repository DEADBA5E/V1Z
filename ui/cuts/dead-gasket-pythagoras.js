// dead-gasket-pythagoras — the Pythagoras tree, a square that grows two
// smaller squares on the legs of a right triangle on its top, and again on
// theirs, until it is a tree. It sprouts a new generation each phrase, the
// newest leaves popping in bright; the whole tree sways with the lows, and a
// drop shakes it and flashes every leaf. Light on nothing: only the squares.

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

const MAX = 10;
let squares = null;   // squares[level] = [[BLx,BLy, ux,uy, nx,ny], ...] in math coords (y up)
let bbox = null;      // { minx, maxx, miny, maxy } of the full tree

function build() {
  if (squares) return;
  squares = Array.from({ length: MAX + 1 }, () => []);
  squares[0].push([0, 0, 1, 0, 0, 1]);          // trunk: BL=(0,0), u=(1,0), n=(0,1)
  for (let l = 1; l <= MAX; l++) {
    for (const [bx, by, ux, uy, nx, ny] of squares[l - 1]) {
      // left child: base at BL+n, edges (u+n)/2 and (n-u)/2
      squares[l].push([bx + nx, by + ny, (ux + nx) / 2, (uy + ny) / 2, (nx - ux) / 2, (ny - uy) / 2]);
      // right child: base at BL+u+n, edges (n-u)/2 and (u+n)/2
      squares[l].push([bx + ux + nx, by + uy + ny, (nx - ux) / 2, (ny - uy) / 2, (ux + nx) / 2, (uy + ny) / 2]);
    }
  }
  let minx = Infinity, maxx = -Infinity, miny = Infinity, maxy = -Infinity;
  for (let l = 0; l <= MAX; l++) for (const [bx, by, ux, uy, nx, ny] of squares[l]) {
    const xs = [bx, bx + ux, bx + ux + nx, bx + nx], ys = [by, by + uy, by + uy + ny, by + ny];
    for (const x of xs) { if (x < minx) minx = x; if (x > maxx) maxx = x; }
    for (const y of ys) { if (y < miny) miny = y; if (y > maxy) maxy = y; }
  }
  bbox = { minx, maxx, miny, maxy };
}

export default {
  name: "dead-gasket-pythagoras",
  about: "the Pythagoras tree: a square sprouting two squares on a right triangle, generation after generation; the lows sway it, a drop shakes and flashes it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    build();
    const d = lastDrop(r, t);

    // a new generation every phrase over an 8-bar loop
    const cyc = (t / (8 * barLen(r))) % 1;
    const depth = Math.max(0, Math.min(MAX, Math.floor(cyc * (MAX + 1))));
    const pop = 1 - ((cyc * (MAX + 1)) % 1);

    // scale the full tree to fit, trunk on the floor, crown under the top
    const S = Math.min((h * 0.9) / (bbox.maxy - bbox.miny), (w * 0.9) / (bbox.maxx - bbox.minx));
    const sway = 0.06 * Math.sin(t * 0.9) * c.low + (d && d.age < beatLen(r) ? 0.1 * Math.sin(t * 20) * (1 - d.age / beatLen(r)) : 0);

    ctx.clearRect(0, 0, w, h);
    ctx.lineJoin = "round";
    ctx.translate(w / 2, h * 0.94);
    ctx.scale(S, -S);
    ctx.rotate(sway);
    ctx.translate(-(bbox.minx + bbox.maxx) / 2, 0);   // centre the crown under the pivot

    const strokeSq = (s) => {
      const [bx, by, ux, uy, nx, ny] = s;
      ctx.moveTo(bx, by); ctx.lineTo(bx + ux, by + uy); ctx.lineTo(bx + ux + nx, by + uy + ny); ctx.lineTo(bx + nx, by + ny); ctx.closePath();
    };

    // the settled generations, faint
    ctx.beginPath();
    for (let l = 0; l < depth; l++) for (const s of squares[l]) strokeSq(s);
    ctx.strokeStyle = "rgba(255,252,246,0.26)";
    ctx.lineWidth = 1.2 / S;
    ctx.stroke();

    // the newest generation, bright, popping as it sprouts
    ctx.beginPath();
    for (const s of squares[depth]) strokeSq(s);
    const bright = 0.55 + 0.45 * (0.3 + 0.7 * c.full) + 0.3 * pop;
    ctx.strokeStyle = `rgba(255,255,252,${Math.min(1, bright)})`;
    ctx.lineWidth = 1.4 / S;
    ctx.stroke();

    // a drop flashes the whole tree
    if (d && d.age < 0.9 * beatLen(r)) {
      const flash = Math.max(0, 1 - d.age / (0.9 * beatLen(r)));
      ctx.beginPath();
      for (let l = 0; l <= depth; l++) for (const s of squares[l]) strokeSq(s);
      ctx.strokeStyle = `rgba(255,255,250,${0.9 * flash})`;
      ctx.lineWidth = 1.7 / S;
      ctx.stroke();
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
  },
};
