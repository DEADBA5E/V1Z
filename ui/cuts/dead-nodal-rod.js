// dead-nodal-rod — a tuning fork rung in a flexural mode.
//
// A clamped beam bends in modes W_n(x) = cosh(β_n x) − cos(β_n x) −
// σ_n(sinh(β_n x) − sin(β_n x)) (Euler–Bernoulli), with β_1 = 1.875,
// β_2 = 4.694, β_3 = 7.855, β_4 = 10.996, β_5 = 14.137 and
// σ_n = (cosh β_n + cos β_n)/(sinh β_n + sin β_n). The free end swings widest,
// and the nodes stay put. Drawn here as a tuning fork: two prongs, each one
// such cantilever, ringing in antiphase so the fork squeezes together and
// apart. The bass picks the mode n, the mids how hard it is struck; a drop
// strikes it hard. Light on nothing.

const TAU = Math.PI * 2;
const BETA = [0, 1.875104, 4.694091, 7.854757, 10.995541, 14.137168];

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

function sigma(n) {
  const b = BETA[n];
  return (Math.cosh(b) + Math.cos(b)) / (Math.sinh(b) + Math.sin(b));
}
// the mode shape, normalised so the free end is 1
function W(n, s) {
  const b = BETA[n], sg = sigma(n);
  const v = Math.cosh(b * s) - Math.cos(b * s) - sg * (Math.sinh(b * s) - Math.sin(b * s));
  return v / (Math.cosh(b) - Math.cos(b) - sg * (Math.sinh(b) - Math.sin(b)));
}
// the interior nodes of the n-th mode, cached
const nodeCache = new Map();
function nodes(n) {
  if (nodeCache.has(n)) return nodeCache.get(n);
  const out = [];
  let prev = W(n, 0), pr = 0;
  for (let i = 1; i <= 800; i++) {
    const s = i / 800;
    const v = W(n, s);
    if (v !== 0 && prev * v < 0) {
      let lo = pr, hi = s;
      for (let it = 0; it < 60; it++) { const mid = (lo + hi) / 2; if (W(n, mid) * prev < 0) hi = mid; else lo = mid; }
      out.push((lo + hi) / 2);
    }
    prev = v; pr = s;
  }
  nodeCache.set(n, out);
  return out;
}

export default {
  name: "dead-nodal-rod",
  about: "a tuning fork ringing in a flexural mode: two cantilever prongs bending in antiphase, their nodes pinned; the bass picks the mode, a drop strikes it hard",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2;
    const tipY = h * 0.20, baseY = h * 0.62, stemY = h * 0.84;
    const gapX = w * 0.055;
    const prongW = Math.max(4, w * 0.013);

    // the mode n from the bass; a drop strikes a high mode
    let n = Math.max(1, Math.min(5, 1 + Math.round(c.low * 4)));
    let flash = 0;
    if (d && d.age < beat * 2) {
      n = 4;
      flash = Math.pow(1 - d.age / (beat * 2), 2);
    }

    // one watchable ring, tied to the beat, so no mode strobes
    const omega = TAU * (r.bpm / 60) * 0.6;
    const osc = Math.cos(omega * t);
    const amp = gapX * (0.35 + 0.45 * c.mid) * (1 + 1.8 * flash);
    const env = Math.min(1, 0.5 + 0.5 * c.full + 0.4 * flash);

    const prong = (clampX, sign) => {
      const S = 64;
      const pts = new Array(S + 1);
      for (let i = 0; i <= S; i++) {
        const s = i / S;
        const x = clampX + sign * amp * W(n, s) * osc;
        const y = tipY + (baseY - tipY) * s;
        pts[i] = [x, y];
      }
      const draw = (lw, a) => {
        ctx.beginPath();
        ctx.moveTo(pts[0][0], pts[0][1]);
        for (let i = 1; i <= S; i++) ctx.lineTo(pts[i][0], pts[i][1]);
        ctx.strokeStyle = `rgba(255,250,242,${a})`;
        ctx.lineWidth = lw;
        ctx.lineCap = "round";
        ctx.stroke();
      };
      draw(prongW + 3, 0.12 * env);
      draw(prongW, 0.75 * env);
      return pts;
    };

    prong(cx - gapX, +1);
    prong(cx + gapX, -1);

    // the fork's body: bridge, stem and foot
    ctx.strokeStyle = `rgba(255,246,232,${0.30 + 0.2 * c.full})`;
    ctx.lineWidth = 2.2;
    ctx.lineCap = "round";
    ctx.beginPath();
    ctx.moveTo(cx - gapX, baseY); ctx.lineTo(cx + gapX, baseY);
    ctx.moveTo(cx, baseY); ctx.lineTo(cx, stemY);
    ctx.stroke();
    ctx.beginPath(); ctx.arc(cx, stemY + 6, 8, 0, TAU);
    ctx.strokeStyle = `rgba(255,246,232,${0.25 + 0.15 * c.full})`;
    ctx.lineWidth = 2.0;
    ctx.stroke();

    // the pinned nodes and free tips
    ctx.fillStyle = `rgba(255,255,250,${0.45 + 0.4 * strike})`;
    ctx.beginPath();
    for (const s of nodes(n)) {
      const y = tipY + (baseY - tipY) * s;
      for (const sx of [cx - gapX, cx + gapX]) {
        ctx.moveTo(sx + 2.0, y); ctx.arc(sx, y, 2.0, 0, TAU);
      }
    }
    ctx.fill();
    ctx.fillStyle = `rgba(255,255,250,${0.7 + 0.3 * strike})`;
    ctx.beginPath();
    for (const sx of [cx - gapX, cx + gapX]) {
      ctx.moveTo(sx + 2.6, tipY); ctx.arc(sx, tipY, 2.6, 0, TAU);
    }
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
