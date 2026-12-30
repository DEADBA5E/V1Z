// dead-gasket-levy — the Lévy C curve, drawn as a pen that writes it out
// stroke by stroke and leaves the ink behind. The whole C hangs ahead of the
// pen as a faint ghost, and the pen fills it in; the full band is the pen's
// speed, the highs sharpen the line. A drop flashes what is written and sends
// the pen back to the start. Light on nothing: only the inked line.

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
  return { beat: b, bar, full: at(t)(e.full), high: at(t)(e.high), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const beatLen = (r) => 60 / r.bpm;

const LEVEL = 13;
let pts = null, N = 0;   // the Lévy C polyline, pts[i] = [x, y]

function build() {
  if (pts) return;
  let s = "F";
  for (let i = 0; i < LEVEL; i++) {
    let out = "";
    for (const ch of s) out += ch === "F" ? "+F--F+" : ch;
    s = out;
  }
  let x = 0, y = 0, dir = 0;
  const raw = [[0, 0]];
  for (const ch of s) {
    if (ch === "F") { x += Math.cos(dir); y += Math.sin(dir); raw.push([x, y]); }
    else if (ch === "+") dir += Math.PI / 4;
    else if (ch === "-") dir -= Math.PI / 4;
  }
  let minx = Infinity, maxx = -Infinity, miny = Infinity, maxy = -Infinity;
  for (const [x, y] of raw) { if (x < minx) minx = x; if (x > maxx) maxx = x; if (y < miny) miny = y; if (y > maxy) maxy = y; }
  const cx = (minx + maxx) / 2, cy = (miny + maxy) / 2;
  const sc = Math.max(maxx - minx, maxy - miny) || 1;
  pts = raw.map(([x, y]) => [(x - cx) / sc, (y - cy) / sc]);
  N = pts.length;
}

export default {
  name: "dead-gasket-levy",
  about: "the Lévy C curve written out by a pen that leaves its ink, the rest hanging as a ghost; the full band is its speed, a drop sends it back to the start",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    build();
    const d = lastDrop(r, t);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.48;
    const head = (t / 11) % 1;                     // one full write every 11 s
    const hi = Math.floor(head * (N - 1));
    const seg = (i) => Math.max(0, Math.min(N - 1, i));

    ctx.clearRect(0, 0, w, h);
    ctx.lineJoin = "round";
    ctx.lineCap = "round";
    ctx.translate(cx, cy);
    ctx.scale(S, S);

    // the C ahead of the pen, a faint ghost
    ctx.beginPath();
    ctx.moveTo(pts[hi][0], pts[hi][1]);
    for (let i = hi + 1; i < N; i++) ctx.lineTo(pts[i][0], pts[i][1]);
    ctx.strokeStyle = "rgba(255,252,246,0.14)";
    ctx.lineWidth = 1.1 / S;
    ctx.stroke();

    // the ink already written, bright
    ctx.beginPath();
    ctx.moveTo(pts[0][0], pts[0][1]);
    for (let i = 1; i <= hi; i++) ctx.lineTo(pts[i][0], pts[i][1]);
    ctx.strokeStyle = `rgba(255,255,252,${0.55 + 0.4 * c.full})`;
    ctx.lineWidth = (1.3 + 0.9 * c.high) / S;
    ctx.stroke();

    // the pen tip
    const hx = pts[hi][0], hy = pts[hi][1];
    ctx.beginPath();
    ctx.arc(hx, hy, 0.03, 0, Math.PI * 2);
    ctx.fillStyle = "rgba(255,255,255,0.95)";
    ctx.fill();

    // a drop flashes the whole C bright
    if (d && d.age < 0.9 * beatLen(r)) {
      const flash = Math.max(0, 1 - d.age / (0.9 * beatLen(r)));
      ctx.beginPath();
      ctx.moveTo(pts[0][0], pts[0][1]);
      for (let i = 1; i < N; i++) ctx.lineTo(pts[i][0], pts[i][1]);
      ctx.strokeStyle = `rgba(255,255,250,${0.9 * flash})`;
      ctx.lineWidth = 1.7 / S;
      ctx.stroke();
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
  },
};
