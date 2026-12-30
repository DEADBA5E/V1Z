// dead-tape-slide — a slide projector changing slides: a clean geometric
// specimen in a bright frame, changed through the projector's own iris, with
// the carousel of slides riding below.
//
// A slide projector holds a light behind a small transparency and throws it
// through a lens; between slides the iris shuts, the carousel advances one
// frame, and the iris opens on the next. Here the slides are eight geometric
// specimens — a circle, a square, a triangle, a pentagram, a spiral, a sine, a
// parabola, a sunburst — each one turning or breathing with its own band, and
// the projector changes them on the phrase. A drop forces the change: the iris
// shuts hard, the lamp flashes, the next slide comes up. Light on nothing: the
// frame, the specimen, the carousel; the scene shows through everything else.

const TAU = Math.PI * 2;
const SUBJECTS = 8;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, bar, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// one of the eight geometric specimens, drawn as a thin white figure
function subject(ctx, k, cx, cy, R, t, c) {
  ctx.lineWidth = Math.max(2, R * 0.045);
  ctx.strokeStyle = "rgba(255,253,248,0.92)";
  ctx.beginPath();
  switch (k % SUBJECTS) {
    case 0: { // a circle, breathing with the lows
      ctx.arc(cx, cy, R * (0.62 + 0.28 * c.low), 0, TAU);
      break;
    }
    case 1: { // a square, turning with the mids
      const ang = t * (0.5 + 0.9 * c.mid), s = R * 0.72;
      for (let i = 0; i < 4; i++) {
        const q = ang + i * TAU / 4;
        const px = cx + s * Math.cos(q), py = cy + s * Math.sin(q);
        i ? ctx.lineTo(px, py) : ctx.moveTo(px, py);
      }
      ctx.closePath();
      break;
    }
    case 2: { // a triangle, turning slowly
      const ang = t * 0.4, s = R * 0.8;
      for (let i = 0; i < 3; i++) {
        const q = ang + i * TAU / 3 - TAU / 2;
        const px = cx + s * Math.cos(q), py = cy + s * Math.sin(q);
        i ? ctx.lineTo(px, py) : ctx.moveTo(px, py);
      }
      ctx.closePath();
      break;
    }
    case 3: { // a pentagram, turning
      const ang = t * 0.3, s = R * 0.8;
      for (let i = 0; i < 5; i++) {
        const q = ang + i * TAU * 2 / 5 - TAU / 2;
        const px = cx + s * Math.cos(q), py = cy + s * Math.sin(q);
        i ? ctx.lineTo(px, py) : ctx.moveTo(px, py);
      }
      ctx.closePath();
      break;
    }
    case 4: { // an Archimedean spiral, turning with the lows
      const turns = 3, n = turns * 42, ang = t * (0.6 + 0.7 * c.low);
      for (let i = 0; i <= n; i++) {
        const u = i / n, th = ang + u * turns * TAU, rr = R * 0.85 * u;
        const px = cx + rr * Math.cos(th), py = cy + rr * Math.sin(th);
        i ? ctx.lineTo(px, py) : ctx.moveTo(px, py);
      }
      break;
    }
    case 5: { // a sine, scrolling with the highs
      const amp = R * 0.5;
      for (let i = 0; i <= 80; i++) {
        const u = i / 80, px = cx - R * 0.88 + u * R * 1.76;
        const py = cy + amp * Math.sin(u * TAU * 2 + t * (2 + 4 * c.high));
        i ? ctx.lineTo(px, py) : ctx.moveTo(px, py);
      }
      break;
    }
    case 6: { // a parabola, opening with the full band
      for (let i = 0; i <= 80; i++) {
        const u = (i / 80) * 2 - 1, lx = u * R * 0.85;
        const py = cy + lx * lx * (0.7 / R) * (0.4 + 0.6 * c.full);
        i ? ctx.lineTo(cx + lx, py) : ctx.moveTo(cx + lx, py);
      }
      break;
    }
    case 7: { // a sunburst of spokes, turning
      const n = 12, ang = t * 0.3, s = R * 0.8;
      for (let i = 0; i < n; i++) {
        const q = ang + i * TAU / n;
        ctx.moveTo(cx, cy);
        ctx.lineTo(cx + s * Math.cos(q), cy + s * Math.sin(q));
      }
      break;
    }
  }
  ctx.stroke();
}

let last = -1, slide = 0, changeT = -1, prLast = -999;

export default {
  name: "dead-tape-slide",
  about: "a slide projector changing slides: eight geometric specimens (circle, square, triangle, pentagram, spiral, sine, parabola, sunburst) turning with their own band, changed through the iris on each phrase; a drop forces the change",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h * 0.45;
    const R = Math.min(w, h) * 0.3;
    const fw = R * 2.4, fh = R * 1.5;

    const dt0 = last < 0 || t < last || t - last > 1 ? 0 : t - last;
    const pr = c.bar < 0 ? 0 : Math.floor(c.bar / 8);
    if (dt0 === 0) {
      // a fresh start shows the current slide settled, not mid-change
      last = t; prLast = pr; slide = pr % SUBJECTS; changeT = t - 1;
    } else {
      last = t;
      // change slides on the phrase; a drop forces one if none just happened
      if (pr !== prLast) { prLast = pr; slide = pr % SUBJECTS; changeT = t; }
      if (d && d.age < 0.3 && t - changeT > 1) { slide = (slide + 1) % SUBJECTS; changeT = t; }
    }

    const chAge = changeT < 0 ? 99 : t - changeT;

    // the slide's frame (the mount)
    ctx.strokeStyle = "rgba(255,252,246,0.7)";
    ctx.lineWidth = 3.2;
    ctx.strokeRect(cx - fw / 2, cy - fh / 2, fw, fh);

    // the specimen, revealed through the iris on a change
    if (chAge < 0.7) {
      const iris = Math.max(1, R * 1.8 * (chAge / 0.7));
      ctx.save();
      ctx.beginPath();
      ctx.arc(cx, cy, iris, 0, TAU);
      ctx.clip();
      subject(ctx, slide, cx, cy, R, t, c);
      ctx.restore();
    } else {
      subject(ctx, slide, cx, cy, R, t, c);
    }

    // the lamp flash on a change
    if (chAge < 0.45) {
      const fl = Math.pow(1 - chAge / 0.45, 2);
      const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, R * 1.6);
      g.addColorStop(0, `rgba(255,254,250,${0.55 * fl})`);
      g.addColorStop(1, "rgba(255,250,240,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(cx, cy, R * 1.6, 0, TAU); ctx.fill();
    }

    // the carousel of slides riding below: the active one lit
    const slot = R * 0.44, cy0 = cy + fh / 2 + R * 0.5;
    for (let j = 0; j < SUBJECTS; j++) {
      const sx = cx + (j - (SUBJECTS - 1) / 2) * slot;
      const active = j === slide;
      ctx.strokeStyle = `rgba(255,252,246,${active ? 0.85 : 0.3})`;
      ctx.lineWidth = active ? 1.6 : 1;
      ctx.strokeRect(sx - slot * 0.42, cy0 - slot * 0.3, slot * 0.84, slot * 0.6);
      ctx.fillStyle = `rgba(255,253,248,${active ? 0.9 : 0.22})`;
      ctx.fillRect(sx - 2, cy0 - 2, 4, 4);
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
