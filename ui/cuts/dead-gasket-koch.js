// dead-gasket-koch — the Koch snowflake, drawn as a laser racing its own
// outline. The full snowflake hangs faint behind a bright comet that traces the
// fractal boundary, leaving a fading tail; the faster the full band, the faster
// the comet. Every beat the head sparks, and a drop flashes the whole
// snowflake and throws the comet ahead. Light on nothing: only the outline.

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
  return { beat: b, phase, full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const beatLen = (r) => 60 / r.bpm;

const LEVEL = 5;
let pts = null, N = 0;   // the closed boundary polyline, pts[i] = [x, y]

function build() {
  if (pts) return;
  const S3 = Math.sqrt(3) / 2;
  const tri = [[0, -1], [S3, 0.5], [-S3, 0.5], [0, -1]];   // apex up, closed
  const koch = (a, b, level) => {
    if (level === 0) return [a, b];
    const dx = b[0] - a[0], dy = b[1] - a[1];
    const p1 = [a[0] + dx / 3, a[1] + dy / 3];
    const p3 = [a[0] + 2 * dx / 3, a[1] + 2 * dy / 3];
    const c = Math.cos(Math.PI / 3), s = Math.sin(Math.PI / 3);
    const ex = p3[0] - p1[0], ey = p3[1] - p1[1];
    const p2 = [p1[0] + ex * c - ey * s, p1[1] + ex * s + ey * c];
    return [...koch(a, p1, level - 1), ...koch(p1, p2, level - 1).slice(1), ...koch(p2, p3, level - 1).slice(1), ...koch(p3, b, level - 1).slice(1)];
  };
  let out = [];
  for (let i = 0; i < 3; i++) {
    const part = koch(tri[i], tri[i + 1], LEVEL);
    out.push(...part.slice(0, -1));
  }
  out.push(out[0]);                    // close the loop
  pts = out;
  N = pts.length;                      // points, so N-1 segments
}

export default {
  name: "dead-gasket-koch",
  about: "the Koch snowflake as a laser tracing its own boundary, tail fading behind; the full band is its speed, a drop flashes the whole snowflake",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    build();
    const d = lastDrop(r, t);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.46;
    const speed = 0.05 + 0.35 * c.full;      // loops a second
    const u = (t * speed) % 1;
    const pos = u * (N - 1);
    const hi = Math.floor(pos), frac = pos - hi;
    const seg = (i) => ((i % (N - 1)) + (N - 1)) % (N - 1);
    const px = pts[hi][0] + (pts[seg(hi + 1)][0] - pts[hi][0]) * frac;
    const py = pts[hi][1] + (pts[seg(hi + 1)][1] - pts[hi][1]) * frac;
    const trail = Math.max(8, Math.floor((N - 1) * 0.10));

    ctx.clearRect(0, 0, w, h);
    ctx.lineJoin = "round";
    ctx.lineCap = "round";
    ctx.translate(cx, cy);
    ctx.scale(S, S);

    // the whole snowflake, faint, as the path the comet will trace
    ctx.beginPath();
    for (let i = 0; i < N; i++) { if (i === 0) ctx.moveTo(pts[i][0], pts[i][1]); else ctx.lineTo(pts[i][0], pts[i][1]); }
    ctx.strokeStyle = "rgba(255,252,246,0.16)";
    ctx.lineWidth = 1.1 / S;
    ctx.stroke();

    // the tail, fading back from the head: two chunks
    const half = Math.floor(trail / 2);
    for (const [from, alpha] of [[half, 0.28], [0, 0.72]]) {
      ctx.beginPath();
      ctx.moveTo(pts[seg(hi - trail)][0], pts[seg(hi - trail)][1]);
      for (let k = trail - 1; k >= from; k--) {
        const p = pts[seg(hi - k)];
        ctx.lineTo(p[0], p[1]);
      }
      ctx.lineTo(px, py);
      ctx.strokeStyle = `rgba(255,255,252,${alpha * (0.6 + 0.4 * c.full)})`;
      ctx.lineWidth = 1.5 / S;
      ctx.stroke();
    }

    // the head: a bright spark, brighter on the beat
    const beatGlow = Math.pow(1 - c.phase, 2);
    ctx.beginPath();
    ctx.arc(px, py, 0.035 + 0.02 * beatGlow, 0, Math.PI * 2);
    ctx.fillStyle = `rgba(255,255,255,${0.9})`;
    ctx.fill();

    // a drop flashes the whole snowflake bright and the tail long
    if (d && d.age < 0.9 * beatLen(r)) {
      const flash = Math.max(0, 1 - d.age / (0.9 * beatLen(r)));
      ctx.beginPath();
      for (let i = 0; i < N; i++) { if (i === 0) ctx.moveTo(pts[i][0], pts[i][1]); else ctx.lineTo(pts[i][0], pts[i][1]); }
      ctx.strokeStyle = `rgba(255,255,250,${0.9 * flash})`;
      ctx.lineWidth = 1.7 / S;
      ctx.stroke();
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
  },
};
