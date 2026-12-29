// dead-sky-lightning — a lightning fork on the drop, always half-lit between
// strikes. Each bolt is a stepped leader: a random walk biased downward that
// forks as it goes (dielectric breakdown simplified to a branching random
// walk), the main channel bright and the branches thin. A kick strikes a fresh
// bolt, the bass is how stormy the sky is, and a drop throws a big forked bolt
// that flashes hard and then dies back to the afterglow.

let seed = 0x9e3779b9;
function rand() {
  seed ^= seed << 13; seed >>>= 0; seed ^= seed >>> 17; seed ^= seed << 5; seed >>>= 0;
  return seed / 4294967296;
}
function rng(n) { seed = (0x9e3779b9 ^ (n * 2654435761)) >>> 0; }

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz;
  const at = (tt) => { const u = Math.max(0, Math.min(e.full.length - 1, tt * hz)); const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i; return (a) => a[i] + (a[j] - a[i]) * f; };
  return { beat: b, phase, bar, low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

let segs = [], strikeAt = -1, nextAt = -1, last = -1;

function genBolt(w, h, power) {
  const segs_ = [];
  const x0 = w * (0.25 + 0.5 * rand());
  const y0 = -h * 0.05;
  const maxDepth = 6 + Math.floor(power * 3);
  const fork = 0.32 + 0.26 * power;

  const walk = (x, y, ang, len, depth) => {
    if (depth > maxDepth || segs_.length > 160) return;
    // the leader jitters hard at first, then settles as it reaches down
    const spread = Math.max(0.22, 0.55 - depth * 0.06);
    const a = ang * 0.9 + (Math.PI / 2) * 0.1 + (rand() - 0.5) * spread;
    const x2 = x + Math.cos(a) * len;
    const y2 = y + Math.sin(a) * len;
    segs_.push({ x1: x, y1: y, x2, y2, d: depth });
    if (y2 > h * 0.95) return;
    // the main channel carries on; forks split off now and then
    walk(x2, y2, a, len * 0.84, depth + 1);
    if (rand() < fork) walk(x2, y2, a + (rand() < 0.5 ? 1 : -1) * (0.4 + rand() * 0.9), len * 0.58, depth + 1);
    if (rand() < fork * 0.5) walk(x2, y2, a - (rand() < 0.5 ? 1 : -1) * (0.4 + rand() * 0.9), len * 0.58, depth + 1);
  };
  walk(x0, y0, Math.PI / 2, h * 0.19, 0);
  return segs_;
}

export default {
  name: "dead-sky-lightning",
  about: "a lightning fork: a stepped leader that branches as it walks down, its main channel bright; a kick strikes a fresh bolt, a drop throws one big forked bolt that flashes and dies back",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);

    if (last < 0 || t < last || t - last > 2) { segs = []; strikeAt = -1; nextAt = -1; last = t; }
    const dt = Math.min(0.1, t - last);
    last = t;

    const storm = Math.max(0, Math.min(1, c.low + 0.3 * c.mid));
    // a drop forces a big fresh bolt; otherwise the sky strikes on its own clock
    if (d && d.age < 0.35 && (strikeAt < 0 || t - strikeAt > 0.3)) {
      rng(Math.floor(t * 4) + 0xd90);
      segs = genBolt(w, h, 1);
      strikeAt = t;
      nextAt = t + 0.9 + 1.5 * (1 - storm);
    } else if (strikeAt < 0 || t >= nextAt) {
      rng(Math.floor(t * 3) + 0xb017);
      segs = genBolt(w, h, storm);
      strikeAt = t;
      nextAt = t + 0.9 + 1.5 * (1 - storm);
    }

    // the bolt's life: a hard flash, a fast decay, then a long dim afterglow
    const age = t - strikeAt;
    let env;
    if (age < 0.12) env = 1;
    else if (age < 0.55) env = 1 - 0.7 * ((age - 0.12) / 0.43);
    else env = Math.max(0.12, 0.3 - 0.18 * ((age - 0.55) / 2));
    const flick = 0.82 + 0.18 * Math.sin(t * 41 + strikeAt * 13);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // a faint glow where the bolt meets the cloud, so the sky reads as charged
    if (segs.length) {
      const gx = segs[0].x1, gy = segs[0].y1;
      const g = ctx.createRadialGradient(gx, gy, 0, gx, gy, h * 0.22);
      g.addColorStop(0, `rgba(255,253,248,${0.22 * env * flick})`);
      g.addColorStop(1, "rgba(255,250,240,0)");
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(gx, gy, h * 0.22, 0, Math.PI * 2);
      ctx.fill();
    }

    // corona: a wide faint pass under everything
    ctx.strokeStyle = `rgba(255,253,250,${0.18 * env * flick})`;
    ctx.lineWidth = 3.4;
    ctx.beginPath();
    for (const s of segs) { ctx.moveTo(s.x1, s.y1); ctx.lineTo(s.x2, s.y2); }
    ctx.stroke();

    // the bright main channel and the thinner branches, by depth
    const passes = [
      { max: 2, lw: 1.6, a: 0.95 },
      { max: 4, lw: 1.1, a: 0.65 },
      { max: 99, lw: 0.8, a: 0.45 },
    ];
    for (const p of passes) {
      ctx.strokeStyle = `rgba(255,255,252,${p.a * env * flick})`;
      ctx.lineWidth = p.lw;
      ctx.beginPath();
      for (const s of segs) { if (s.d <= p.max) { ctx.moveTo(s.x1, s.y1); ctx.lineTo(s.x2, s.y2); } }
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
