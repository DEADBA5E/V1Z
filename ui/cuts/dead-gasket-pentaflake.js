// dead-gasket-pentaflake — the pentaflake, a regular pentagon replaced by six
// smaller pentagons (five around, one inverted inside), each of them again, a
// five-fold gasket built on the golden ratio. It grows a new generation each
// phrase and turns slowly on its axis, the newest pentagons popping in bright;
// a drop flashes the whole five-fold. Light on nothing: only the pentagons.

const PHI = (1 + Math.sqrt(5)) / 2;
const SCL = 1 / (PHI * PHI);                       // the child scale, 1/φ²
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
let levels = null;   // levels[level] = [[cx, cy, radius, rot], ...] in math coords

function build() {
  if (levels) return;
  levels = Array.from({ length: MAX + 1 }, () => []);
  const grow = (cx, cy, radius, rot, level) => {
    levels[level].push([cx, cy, radius, rot]);
    if (level === MAX) return;
    grow(cx, cy, radius * SCL, rot + Math.PI, level + 1);      // the inverted centre
    for (let k = 0; k < 5; k++) {
      const a = rot + Math.PI / 2 + k * TAU / 5;
      grow(cx + (radius / PHI) * Math.cos(a), cy + (radius / PHI) * Math.sin(a), radius * SCL, rot + k * TAU / 5, level + 1);
    }
  };
  grow(0, 0, 1, 0, 0);
}

export default {
  name: "dead-gasket-pentaflake",
  about: "the pentaflake: a pentagon replaced by six smaller pentagons on the golden ratio, generation after generation, turning slowly; a drop flashes the five-fold",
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

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.47;
    const ang = t * 0.10;                         // a slow five-fold turn

    ctx.clearRect(0, 0, w, h);
    ctx.lineJoin = "round";
    ctx.translate(cx, cy);
    ctx.scale(S, -S);
    ctx.rotate(ang);

    const pent = (p) => {
      const [px, py, rad, rot] = p;
      for (let k = 0; k < 5; k++) {
        const a = rot + Math.PI / 2 + k * TAU / 5;
        const vx = px + rad * Math.cos(a), vy = py + rad * Math.sin(a);
        if (k === 0) ctx.moveTo(vx, vy); else ctx.lineTo(vx, vy);
      }
      ctx.closePath();
    };

    // the settled generations, faint
    ctx.beginPath();
    for (let l = 0; l < depth; l++) for (const p of levels[l]) pent(p);
    ctx.strokeStyle = "rgba(255,252,246,0.26)";
    ctx.lineWidth = 1.2 / S;
    ctx.stroke();

    // the newest generation, bright, popping as it lands
    ctx.beginPath();
    for (const p of levels[depth]) pent(p);
    const bright = 0.55 + 0.45 * (0.3 + 0.7 * c.full) + 0.3 * pop;
    ctx.strokeStyle = `rgba(255,255,252,${Math.min(1, bright)})`;
    ctx.lineWidth = 1.4 / S;
    ctx.stroke();

    // a drop flashes the whole five-fold
    if (d && d.age < 0.9 * beatLen(r)) {
      const flash = Math.max(0, 1 - d.age / (0.9 * beatLen(r)));
      ctx.beginPath();
      for (let l = 0; l <= depth; l++) for (const p of levels[l]) pent(p);
      ctx.strokeStyle = `rgba(255,255,250,${0.9 * flash})`;
      ctx.lineWidth = 1.7 / S;
      ctx.stroke();
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
  },
};
