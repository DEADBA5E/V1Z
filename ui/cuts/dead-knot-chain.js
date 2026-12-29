// dead-knot-chain — a chain of linked rings, draped and swaying.
//
// Six round rings, each linked to its neighbours and unlinked from the rest:
// even rings lie one way and odd rings the other, each odd ring offset so it
// threads the even ring before it — the links of a real chain. The chain
// hangs down the frame and sways as a pendulum, its links drawn back to front
// by depth so the nearer arc of each ring lies over the farther. The bass
// swings the chain, and each beat sends a wave of light down its links; a
// drop swings the whole chain wide and lets every ring glow. Light on
// nothing: the backdrop shows through the rings.

const TAU = Math.PI * 2;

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
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const NR = 6, D = 0.5, OFF = 1.8, RR = 1.0;

// a ring in the hanging chain: even rings in the XZ-plane, odd in the YZ-plane
function ringPoints(k, n = 40) {
  const pts = [];
  for (let s = 0; s <= n; s++) {
    const th = TAU * s / n;
    if (k % 2 === 0) pts.push([RR * Math.cos(th), D * k, RR * Math.sin(th)]);
    else pts.push([0, D * k + RR * Math.cos(th), OFF + RR * Math.sin(th)]);
  }
  return pts;
}

export default {
  name: "dead-knot-chain",
  about: "a chain of six linked rings, each threaded to its neighbour, hanging and swaying as a pendulum; the bass swings it, each beat sends a wave of light down it, a drop swings it wide",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const cx = w / 2;
    const S = Math.min(w, h) * 0.20;

    let swing = 0;
    if (d && d.age < 2 * beat) {
      const k = d.age / (2 * beat);
      swing = Math.sin(Math.PI * Math.min(1, k));
    }

    // the chain hangs down; sway as a pendulum, faster and wider with the bass
    const sway = (0.10 + 0.55 * c.low) * Math.sin(t * (0.9 + 1.2 * c.low)) + swing * 0.9;
    const cosS = Math.cos(sway), sinS = Math.sin(sway);
    const turn = t * 0.06;
    const cosY = Math.cos(turn), sinY = Math.sin(turn);

    // centre the chain's extent (y 0..2.5 plus the rings) before scaling
    const y0 = D * (NR - 1);
    const segs = [];
    let zmin = 1e9, zmax = -1e9;
    for (let k = 0; k < NR; k++) {
      const ring = ringPoints(k);
      const pr = [];
      for (const [X, Y, Z] of ring) {
        // sway about the top (pivot at the first ring), then a slow turn
        const Yy = Y - y0 * 0.0;
        let x = X * cosS - Yy * sinS;
        let yy = X * sinS + Yy * cosS;
        let z = Z;
        let x2 = x * cosY + z * sinY, z2 = -x * sinY + z * cosY;
        pr.push([cx + x2 * S, h * 0.5 + (yy - y0 * 0.5) * S, z2]);
      }
      for (let s = 0; s < pr.length - 1; s++) {
        const a = pr[s], b = pr[s + 1];
        segs.push([a[0], a[1], b[0], b[1], (a[2] + b[2]) / 2, k]);
      }
    }
    for (const s of segs) { if (s[4] < zmin) zmin = s[4]; if (s[4] > zmax) zmax = s[4]; }
    const zr = Math.max(1e-6, zmax - zmin);
    segs.sort((a, b) => a[4] - b[4]);

    const strike = Math.pow(1 - c.phase, 2);
    const glow = d && d.age < beat ? Math.pow(1 - d.age / beat, 2) : 0;

    ctx.globalCompositeOperation = "lighter";
    for (const [x0, y0s, x1, y1s, z, k] of segs) {
      const depth = (z - zmin) / zr;
      // a wave of light travels down the chain each beat
      const wave = Math.pow(1 - ((c.phase + k / (NR - 1)) % 1), 2);
      const alpha = Math.min(1, (0.16 + 0.7 * depth) * (0.55 + 0.45 * c.full) * (0.6 + 0.4 * wave) + 0.35 * glow);
      const lw = Math.max(0.9, (0.8 + 2.3 * depth) * (1 + 0.5 * strike) * (S / 55));
      ctx.strokeStyle = `rgba(255,251,244,${alpha})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      ctx.moveTo(x0, y0s);
      ctx.lineTo(x1, y1s);
      ctx.stroke();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
