// dead-gasket-hilbert — the Hilbert curve, a snake that fills a square maze,
// drawn as a long glowing body winding through it. The head leads a trail that
// fades behind it, so the maze is written and unwritten as the snake travels;
// the full band is its speed, the lows fatten it, and a drop flashes the whole
// maze the snake has just traced. Light on nothing: only the snake.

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

const LEVEL = 5;
let pts = null, N = 0;   // the Hilbert polyline, pts[i] = [x, y]

function build() {
  if (pts) return;
  let s = "A";
  for (let i = 0; i < LEVEL; i++) {
    let out = "";
    for (const ch of s) {
      if (ch === "A") out += "-BF+AFA+FB-";
      else if (ch === "B") out += "+AF-BFB-FA+";
      else out += ch;
    }
    s = out;
  }
  let x = 0, y = 0, dir = 0;
  const raw = [[0, 0]];
  for (const ch of s) {
    if (ch === "F") { x += Math.cos(dir); y += Math.sin(dir); raw.push([x, y]); }
    else if (ch === "+") dir += Math.PI / 2;
    else if (ch === "-") dir -= Math.PI / 2;
  }
  let minx = Infinity, maxx = -Infinity, miny = Infinity, maxy = -Infinity;
  for (const [x, y] of raw) { if (x < minx) minx = x; if (x > maxx) maxx = x; if (y < miny) miny = y; if (y > maxy) maxy = y; }
  const cx = (minx + maxx) / 2, cy = (miny + maxy) / 2;
  const sc = Math.max(maxx - minx, maxy - miny) || 1;
  pts = raw.map(([x, y]) => [(x - cx) / sc, (y - cy) / sc]);
  N = pts.length;
}

export default {
  name: "dead-gasket-hilbert",
  about: "the Hilbert curve as a snake writing a square maze, its body fading behind it; the full band is its speed, a drop flashes the maze it has traced",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    build();
    const d = lastDrop(r, t);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.46;
    const speed = 0.05 + 0.35 * c.full;        // loops a second
    const u = (t * speed) % 1;
    const pos = u * (N - 1);
    const hi = Math.floor(pos), frac = pos - hi;
    const seg = (i) => ((i % (N - 1)) + (N - 1)) % (N - 1);
    const px = pts[hi][0] + (pts[seg(hi + 1)][0] - pts[hi][0]) * frac;
    const py = pts[hi][1] + (pts[seg(hi + 1)][1] - pts[hi][1]) * frac;
    const trail = Math.max(12, Math.floor((N - 1) * 0.25));

    ctx.clearRect(0, 0, w, h);
    ctx.lineJoin = "round";
    ctx.lineCap = "round";
    ctx.translate(cx, cy);
    ctx.scale(S, S);

    // the body, fading from the head back along the trail
    const chunks = 5;
    const lw = (1.2 + 1.6 * c.low) / S;
    for (let k = 0; k < chunks; k++) {
      const a0 = Math.floor(trail * k / chunks), a1 = Math.floor(trail * (k + 1) / chunks);
      ctx.beginPath();
      ctx.moveTo(pts[seg(hi - a1)][0], pts[seg(hi - a1)][1]);
      for (let i = a1 - 1; i >= a0; i--) { const p = pts[seg(hi - i)]; ctx.lineTo(p[0], p[1]); }
      ctx.lineTo(px, py);
      const alpha = 0.9 * Math.pow(1 - k / chunks, 1.4) * (0.5 + 0.5 * c.full);
      ctx.strokeStyle = `rgba(255,255,252,${alpha})`;
      ctx.lineWidth = lw;
      ctx.stroke();
    }

    // the head, a bright dot
    ctx.beginPath();
    ctx.arc(px, py, (0.02 + 0.012 * c.full), 0, Math.PI * 2);
    ctx.fillStyle = "rgba(255,255,255,0.95)";
    ctx.fill();

    // a drop flashes the whole maze
    if (d && d.age < 0.9 * beatLen(r)) {
      const flash = Math.max(0, 1 - d.age / (0.9 * beatLen(r)));
      ctx.beginPath();
      ctx.moveTo(pts[0][0], pts[0][1]);
      for (let i = 1; i < N; i++) ctx.lineTo(pts[i][0], pts[i][1]);
      ctx.strokeStyle = `rgba(255,255,250,${0.85 * flash})`;
      ctx.lineWidth = (1.5 + 1.4 * c.low) / S;
      ctx.stroke();
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
  },
};
